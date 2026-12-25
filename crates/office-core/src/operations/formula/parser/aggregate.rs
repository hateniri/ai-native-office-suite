use super::*;

fn numeric_column(c: &Column) -> bool {
    matches!(c.column_type.as_str(), "number" | "currency" | "formula")
}

struct Criterion<'a> {
    column: &'a Column,
    operator: &'static str,
    operand: Scalar,
}

impl<'a> Criterion<'a> {
    fn new(column: &'a Column, test: Scalar) -> Result<Self> {
        let mut operator = "=";
        let mut operand = test;
        if let Scalar::Stored(Value::String(s)) = &operand
            && let Some((op, rhs)) = ["<>", "<=", ">=", "=", "<", ">"]
                .into_iter()
                .find_map(|op| s.strip_prefix(op).map(|rhs| (op, rhs)))
        {
            operator = op;
            operand = if numeric_column(column) {
                Scalar::Number(exact(&rhs.trim().parse().map_err(|_| mismatch())?)?)
            } else if column.column_type == "bool" && matches!(op, "=" | "<>") {
                Scalar::Stored(Value::Bool(rhs.parse().map_err(|_| mismatch())?))
            } else {
                Scalar::Stored(Value::String(rhs.to_owned()))
            };
        }
        let typed = match &operand {
            Scalar::Number(_) => numeric_column(column),
            Scalar::Stored(Value::Bool(_)) => column.column_type == "bool",
            Scalar::Stored(Value::String(_)) => matches!(
                column.column_type.as_str(),
                "text" | "enum" | "date" | "datetime" | "link" | "attachment"
            ),
            _ => false,
        };
        if !typed {
            return Err(mismatch());
        }
        Ok(Self {
            column,
            operator,
            operand,
        })
    }

    fn matches(&self, cell: Scalar) -> Result<bool> {
        let order = match (&cell, &self.operand) {
            (Scalar::Stored(Value::Null), _) => return Ok(false),
            (Scalar::Number(a), Scalar::Number(b)) => a.cmp(b),
            (Scalar::Stored(Value::String(a)), Scalar::Stored(Value::String(b))) => a.cmp(b),
            (Scalar::Stored(Value::Bool(a)), Scalar::Stored(Value::Bool(b))) => a.cmp(b),
            _ => return Err(mismatch()),
        };
        Ok(match self.operator {
            "<>" => order.is_ne(),
            "<" => order.is_lt(),
            "<=" => order.is_le(),
            ">" => order.is_gt(),
            ">=" => order.is_ge(),
            _ => order.is_eq(),
        })
    }
}

impl<'b> Parser<'_, '_, 'b> {
    pub(super) fn column_aggregate(&mut self, op: &str) -> Result<Scalar> {
        let name = self.name()?;
        if !self.input.trim_start().starts_with(')') {
            return Err(syntax("集計対象の列を1つ指定してください。"));
        }
        let mut count = 0usize;
        let mut total = BigRational::zero();
        let mut extreme = None;
        let mut collect = |value: Scalar| -> Result<()> {
            match value {
                Scalar::Stored(Value::Null) => return Ok(()),
                _ if op == "COUNTA" => {}
                Scalar::Number(n) => match op {
                    "SUM" | "AVERAGE" => total += n,
                    "MIN" if extreme.as_ref().is_none_or(|v| &n < v) => extreme = Some(n),
                    "MAX" if extreme.as_ref().is_none_or(|v| &n > v) => extreme = Some(n),
                    _ => {}
                },
                _ => return Err(mismatch()),
            }
            count += 1;
            Ok(())
        };
        let key = match self.evaluator.range_column(self.scope, name) {
            Ok((table, col)) => {
                if op != "COUNTA" && !numeric_column(col) {
                    return Err(mismatch());
                }
                let key = match op {
                    "SUM" => Some(ColumnAggregate::Sum),
                    "AVERAGE" => Some(ColumnAggregate::Average),
                    "MIN" => Some(ColumnAggregate::Min),
                    "MAX" => Some(ColumnAggregate::Max),
                    "COUNTA" => Some(ColumnAggregate::CountA),
                    _ => None,
                }
                .map(|kind| (table.id, col.id, kind));
                if let Some(key) = key
                    && let Some(value) = self.evaluator.column_totals.get(&key)
                {
                    return Ok(value.clone());
                }
                for row in &table.rows {
                    collect(self.evaluator.row_value(table, row, col)?)?;
                }
                key
            }
            Err(column_error) => {
                let Some((layout, area)) = self.evaluator.layout_range(self.scope, name)? else {
                    return Err(column_error);
                };
                for cell in area {
                    collect(self.evaluator.layout_value(layout, cell)?)?;
                }
                None
            }
        };
        let result = match op {
            "SUM" => limit(total),
            "AVERAGE" if count == 0 => {
                Err(error("div_by_zero", "平均の対象となる数値がありません。"))
            }
            "AVERAGE" => limit(total / BigInt::from(count)),
            "MIN" | "MAX" => extreme.map_or(Ok(Scalar::Stored(Value::Null)), limit),
            _ => Ok(Scalar::Number(BigRational::from_integer(count.into()))),
        }?;
        if let Some(key) = key
            && self.evaluator.cacheable()
        {
            self.evaluator.column_totals.insert(key, result.clone());
        }
        Ok(result)
    }

    fn lookup_name(&mut self) -> Result<String> {
        self.input = self.input.trim_start();
        if self.input.starts_with('"') {
            self.string_literal()
        } else {
            self.name().map(str::to_owned)
        }
    }

    pub(super) fn lookup(&mut self, depth: usize) -> Result<Scalar> {
        let key = self.comparison(depth)?;
        self.expect(',')?;
        let range = self.lookup_name()?;
        self.expect(',')?;
        let name = self.lookup_name()?;
        if !self.input.trim_start().starts_with(')') {
            return Err(syntax("LOOKUP には値、範囲、返却列を指定してください。"));
        }
        let table = self
            .evaluator
            .table(self.scope, &range)
            .map_err(|_| reference(&range))?;
        let first = table.columns.first().ok_or_else(|| reference(&range))?;
        let result = column(table, &name).map_err(|_| reference(&name))?;
        for row in &table.rows {
            if self.evaluator.row_value(table, row, first)?.equals(&key) {
                return self.evaluator.row_value(table, row, result);
            }
        }
        Err(error(
            "unresolved_reference",
            format!("「{range}」に該当する行がありません。"),
        ))
    }

    fn column_in(&mut self, t: &TableSheet) -> Result<&'b Column> {
        let name = self.name()?;
        let (other, col) = self.evaluator.range_column(self.scope, name)?;
        if other.id != t.id {
            return Err(error(
                "range_mismatch",
                "条件列と集計列は同じ明細表で指定してください。",
            ));
        }
        Ok(col)
    }

    fn criterion(&mut self, col: &'b Column, depth: usize) -> Result<Criterion<'b>> {
        self.expect(',')?;
        Criterion::new(col, self.comparison(depth)?)
    }

    pub(super) fn aggregate(&mut self, op: &str, depth: usize) -> Result<Scalar> {
        let name = self.name()?;
        let (t, first) = self.evaluator.range_column(self.scope, name)?;
        let mut criteria = Vec::new();
        let sum = match op {
            "SUMIF" | "COUNTIF" => {
                criteria.push(self.criterion(first, depth)?);
                if op == "SUMIF" {
                    self.expect(',')?;
                    Some(self.column_in(t)?)
                } else {
                    None
                }
            }
            "SUMIFS" | "COUNTIFS" => {
                let mut col = if op == "SUMIFS" {
                    self.expect(',')?;
                    self.column_in(t)?
                } else {
                    first
                };
                loop {
                    criteria.push(self.criterion(col, depth)?);
                    if !self.take(',') {
                        break;
                    }
                    col = self.column_in(t)?;
                }
                (op == "SUMIFS").then_some(first)
            }
            _ => unreachable!(),
        };
        if sum.is_some_and(|col| !numeric_column(col)) {
            return Err(mismatch());
        }
        let mut total = BigRational::zero();
        'rows: for row in &t.rows {
            for test in &criteria {
                if !test.matches(self.evaluator.row_value(t, row, test.column)?)? {
                    continue 'rows;
                }
            }
            if let Some(col) = sum {
                if let Some(n) = self.evaluator.row_value(t, row, col)?.numeric()? {
                    total += n;
                }
            } else {
                total += BigInt::from(1);
            }
        }
        limit(total)
    }
}
