//! Numbers that binary64 would change, which keep the digits they were written with.
//!
//! A long identifier read as binary64 silently becomes another one. So a number is only
//! reduced to binary64 if printing that gives the same value again (approved deviation
//! E-004).

use crate::tokenizer::parse_decimal;
use crate::{CoreError, Scalar};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

/// A number whose value printing it as binary64 would change, such as
/// `12345678901234567890` or `1e400`.
///
/// It is spelled as it was written, corrected only where that is not JSON. Two of them are
/// equal if their values are, however they are spelled: `1e400` is `10e399`. An exponent of
/// more than 18 digits is the exception: such numbers may count as different although they
/// are not. None is ever equal to a [`Scalar::Number`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LongNumber(Box<str>);
impl LongNumber {
    /// The number in JSON.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl PartialEq for LongNumber {
    fn eq(&self, other: &Self) -> bool {
        Decimal::of(&self.0) == Decimal::of(&other.0)
    }
}
impl Eq for LongNumber {}
impl Hash for LongNumber {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let number = Decimal::of(&self.0);
        (number.negative, number.exponent, number.far).hash(state);
        number.digits().for_each(|digit| state.write_u8(digit));
    }
}
impl From<LongNumber> for String {
    fn from(number: LongNumber) -> Self {
        number.0.into()
    }
}
impl TryFrom<String> for LongNumber {
    type Error = &'static str;

    /// Accepts only what [`as_str`](Self::as_str) can return.
    fn try_from(text: String) -> Result<Self, Self::Error> {
        // Rust also reads infinity and NaN, in letters this alphabet excludes.
        let decimal = |c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E');
        if text.chars().all(decimal) {
            if let Ok(Some(Scalar::LongNumber(number))) = read(&text) {
                if *number.0 == *text {
                    return Ok(number);
                }
            }
        }
        Err("not a JSON number that binary64 would change")
    }
}

/// The number a text in the scanner's decimal alphabet spells, if it does.
pub(crate) fn read(text: &str) -> Result<Option<Scalar>, CoreError> {
    let Some(value) = parse_decimal(text)? else {
        return Ok(None);
    };
    // Up to 15 digits always survive, except next to zero, where binary64 has fewer.
    let survives = (text.len() <= 15 && value.is_normal()) || text == "0" || {
        let mut buffer = ryu_js::Buffer::new();
        let printed = buffer.format(value);
        // Most are spelled as they print, which is quicker to see.
        value.is_finite() && (printed == text || Decimal::of(printed) == Decimal::of(text))
    };
    Ok(Some(if survives {
        Scalar::Number(value)
    } else {
        Scalar::LongNumber(LongNumber(spell(text)?.into_boxed_str()))
    }))
}

/// Correct what JSON does not allow: a plus sign, extra leading zeros, and a point without
/// digits on both sides.
fn spell(text: &str) -> Result<String, CoreError> {
    let (mantissa, exponent) = text.split_at(text.find(['e', 'E']).unwrap_or(text.len()));
    let unsigned = mantissa.trim_start_matches(['+', '-']);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let whole = whole.trim_start_matches('0');
    let parts = [
        if mantissa.starts_with('-') { "-" } else { "" },
        if whole.is_empty() { "0" } else { whole },
        if fraction.is_empty() { "" } else { "." },
        fraction,
        exponent,
    ];
    let mut out = String::new();
    out.try_reserve_exact(parts.iter().map(|part| part.len()).sum())
        .map_err(|_| CoreError::Allocation)?;
    out.extend(parts);
    Ok(out)
}

/// A decimal number apart from how it is spelled: its digits without zeros around them, and
/// the power of ten its last digit stands for.
struct Decimal<'a> {
    negative: bool,
    /// The digits before the point, then those after it.
    whole: &'a str,
    fraction: &'a str,
    exponent: i64,
    /// An exponent too large to add to, with whether it is negative.
    far: Option<(bool, &'a str)>,
}
impl<'a> Decimal<'a> {
    /// Of a text that spells a number.
    fn of(text: &'a str) -> Self {
        let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, ""));
        let unsigned = mantissa.trim_start_matches(['+', '-']);
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let mut whole = whole.trim_start_matches('0');
        let mut fraction = fraction.trim_end_matches('0');
        // Lengths of real slices fit i64.
        let mut shift = -(fraction.len() as i64);
        if fraction.is_empty() {
            let digits = whole.trim_end_matches('0');
            shift = (whole.len() - digits.len()) as i64;
            whole = digits;
        } else if whole.is_empty() {
            fraction = fraction.trim_start_matches('0');
        }
        if whole.is_empty() && fraction.is_empty() {
            return Self {
                negative: false,
                whole,
                fraction,
                exponent: 0,
                far: None,
            };
        }
        let below = exponent.starts_with('-');
        let power = exponent.trim_start_matches(['+', '-', '0']);
        let near = (power.len() <= 18).then(|| power.parse::<i64>().unwrap_or(0));
        Self {
            negative: mantissa.starts_with('-'),
            whole,
            fraction,
            exponent: shift + near.map_or(0, |near| if below { -near } else { near }),
            far: near.is_none().then_some((below, power)),
        }
    }
    fn digits(&self) -> impl Iterator<Item = u8> + 'a {
        self.whole.bytes().chain(self.fraction.bytes())
    }
}
impl PartialEq for Decimal<'_> {
    fn eq(&self, other: &Self) -> bool {
        (self.negative, self.exponent, self.far) == (other.negative, other.exponent, other.far)
            && self.digits().eq(other.digits())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn long(text: &str) -> Option<String> {
        match read(text).unwrap() {
            Some(Scalar::LongNumber(number)) => Some(number.into()),
            Some(Scalar::Number(_)) => None,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn numbers_binary64_prints_with_the_same_value_become_binary64() {
        for text in [
            "0",
            "-0",
            "0.000",
            "-0e999999999999999999999",
            "0e-400",
            "1.0",
            "1.50",
            "1e2",
            "007",
            "0.1",
            "123456789012345",
            "1234567890123456",
            "9007199254740992",
            "0.30000000000000004",
            "100000000000000000000000",
            "1e23",
            "1.7976931348623157e308",
            "5e-324",
            "2.5e-323",
            "0.0000000000000000000000000000001",
            "12300000000000000000000e-20",
            "1000000000000000000000000000000000000e-36",
            "+1.",
            ".5e1",
        ] {
            assert_eq!(long(text), None, "{text}");
        }
    }

    #[test]
    fn all_others_keep_their_digits_and_become_json() {
        for (text, expected) in [
            ("12345678901234567890", "12345678901234567890"),
            ("9007199254740993", "9007199254740993"),
            ("9007199254740993.0", "9007199254740993.0"),
            ("-3.14159265358979323846", "-3.14159265358979323846"),
            // The nearest binary64 prints as 0.1, which is another value.
            ("0.1000000000000000055", "0.1000000000000000055"),
            ("1E400", "1E400"),
            ("-1e+0400", "-1e+0400"),
            ("1e-400", "1e-400"),
            // Few digits, but binary64 has even fewer this close to zero.
            ("1.2345e-320", "1.2345e-320"),
            ("6e-324", "6e-324"),
            ("+12345678901234567890", "12345678901234567890"),
            ("-0012345678901234567890", "-12345678901234567890"),
            (".12345678901234567891", "0.12345678901234567891"),
            ("-000.12345678901234567891", "-0.12345678901234567891"),
            ("12345678901234567890.", "12345678901234567890"),
            ("5.e400", "5e400"),
            ("+.5E400", "0.5E400"),
        ] {
            assert_eq!(long(text).as_deref(), Some(expected), "{text}");
            let again = LongNumber::try_from(expected.to_owned()).unwrap();
            assert_eq!(again.as_str(), expected);
        }
    }

    #[test]
    fn long_numbers_are_equal_by_value() {
        let number = |text: &str| LongNumber::try_from(text.to_owned()).unwrap();
        let same = [
            "1e400",
            "10e399",
            "1.0E+400",
            "0.1e401",
            "0.0010e403",
            "100e0398",
        ];
        let known: HashSet<_> = same.map(number).into();
        assert_eq!(known.len(), 1);
        for other in [
            "-1e400",
            "1e401",
            "1e-400",
            "11e399",
            "1.00000000000000000001e400",
            "1e1000000000000000000000",
            "1e-1000000000000000000000",
        ] {
            assert_ne!(number(other), number("1e400"), "{other}");
        }
        assert_eq!(
            number("1e1000000000000000000000"),
            number("1.0E+01000000000000000000000")
        );
        assert_ne!(
            number("1e1000000000000000000000"),
            number("1e1000000000000000000001")
        );
        assert_ne!(
            number("1e1000000000000000000000"),
            number("1e-1000000000000000000000")
        );
    }

    #[test]
    fn only_what_needs_it_can_be_made_a_long_number() {
        for text in [
            "1", "1e2", "", "inf", "NaN", "infinity", "+1e400", "01e400", "1e400 ", "1e",
        ] {
            assert!(LongNumber::try_from(text.to_owned()).is_err(), "{text}");
        }
    }
}
