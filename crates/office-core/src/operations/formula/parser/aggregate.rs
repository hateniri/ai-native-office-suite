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
            "SUM" => Some(first),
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
