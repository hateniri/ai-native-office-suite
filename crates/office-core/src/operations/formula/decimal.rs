use super::{Problem, Result};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use serde_json::{Number, Value};
pub(super) const MAX_DECIMAL_DIGITS: usize = 4096;
fn precision_limit() -> Problem {
    Problem::unsupported("行内演算の十進桁数の上限を超えています。")
}
pub(crate) fn exact(number: &Number) -> Result<BigRational> {
    let repr = number.to_string();
    let (mantissa, exponent) = repr.split_once(['E', 'e']).unwrap_or((&repr, "0"));
    let (whole, fractional) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fractional}");
    if digits.len() > MAX_DECIMAL_DIGITS {
        return Err(precision_limit());
    }
    let exponent: i32 = exponent.parse().map_err(|_| precision_limit())?;
    let shift = exponent
        .checked_sub(fractional.len() as i32)
        .ok_or_else(precision_limit)?;
    if shift.unsigned_abs() > MAX_DECIMAL_DIGITS as u32 {
        return Err(precision_limit());
    }
    let n: BigInt = digits
        .parse()
        .map_err(|_| super::error("invalid_number", "数値が不正です。"))?;
    let scale = BigInt::from(10u8).pow(shift.unsigned_abs());
    Ok(if shift < 0 {
        BigRational::new(n, scale)
    } else {
        BigRational::from_integer(n * scale)
    })
}
pub(super) fn json_number(q: BigRational) -> Result<Value> {
    let mut denom = q.denom().clone();
    let mut places = 0;
    for factor in [2u8, 5] {
        let mut power = 0;
        while (&denom % factor).is_zero() {
            denom /= factor;
            power += 1;
            if power > MAX_DECIMAL_DIGITS {
                return Err(precision_limit());
            }
        }
        places = places.max(power);
    }
    if !denom.is_one() {
        return Err(Problem::unsupported("循環小数の丸め方式は未対応です。"));
    }
    let coefficient = (q * BigInt::from(10u8).pow(places as u32)).to_integer();
    let sign = if coefficient.is_negative() { "-" } else { "" };
    let mut digits = format!("{:0>width$}", coefficient.abs(), width = places + 1);
    if places != 0 {
        digits.insert(digits.len() - places, '.');
    }
    let n = format!("{sign}{digits}")
        .parse()
        .map_err(|_| super::error("invalid_number", "計算結果を数値に変換できません。"))?;
    Ok(Value::Number(n))
}
