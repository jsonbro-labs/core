use crate::{tokenizer::parse_decimal, CoreError};
use serde::{Deserialize, Serialize};
use std::convert::Infallible;

/// An owned JavaScript string, including isolated UTF-16 surrogates.
///
/// Serialisation uses code-unit arrays so strict JSON transports remain lossless.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct JsString(Box<[u16]>);

impl JsString {
    /// Own a sequence of UTF-16 code units without replacement or validation.
    pub fn from_units(units: Vec<u16>) -> Self {
        Self(units.into_boxed_slice())
    }
    /// Borrow the exact code units.
    pub fn units(&self) -> &[u16] {
        &self.0
    }
    /// Count UTF-16 code units, not bytes or graphemes.
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// Whether this string contains no code units.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Convert to UTF-8, rejecting any isolated surrogate.
    pub fn to_utf8(&self) -> Result<String, CoreError> {
        String::from_utf16(&self.0).map_err(|_| CoreError::InvalidUtf16)
    }
    /// Convert for explicitly lossy display, replacing isolated surrogates.
    pub fn to_utf8_lossy(&self) -> String {
        String::from_utf16_lossy(&self.0)
    }
    /// Encode as a JSON string literal, escaping isolated surrogates.
    pub fn to_json(&self) -> String {
        let mut out = Vec::with_capacity(self.0.len() + 2);
        let Ok(()) = write_json::<Infallible>(&self.0, &mut |units| {
            out.extend_from_slice(units);
            Ok(())
        });
        // Isolated surrogates were escaped above, so nothing is replaced here.
        String::from_utf16_lossy(&out)
    }
    /// UTF-8 byte offset for a UTF-16 boundary in a fully representable string.
    /// Returns None for an invalid index, surrogate interior, or ill-formed string.
    pub fn utf8_offset(&self, offset: usize) -> Option<usize> {
        let text = self.to_utf8().ok()?;
        if offset == self.len() {
            return Some(text.len());
        }
        let mut units = 0;
        for (byte, ch) in text.char_indices() {
            if units == offset {
                return Some(byte);
            }
            units += ch.len_utf16();
        }
        None
    }
}
impl From<&str> for JsString {
    fn from(value: &str) -> Self {
        Self(value.encode_utf16().collect())
    }
}
impl From<String> for JsString {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}
/// Emit the `JSON.stringify` spelling of a string as UTF-16 runs.
pub(crate) fn write_json<E>(
    units: &[u16],
    emit: &mut impl FnMut(&[u16]) -> Result<(), E>,
) -> Result<(), E> {
    emit(&[34])?;
    let (mut run, mut i) = (0, 0);
    while let Some(&unit) = units.get(i) {
        let short = match unit {
            8 => Some(98),
            9 => Some(116),
            10 => Some(110),
            12 => Some(102),
            13 => Some(114),
            34 | 92 => Some(unit),
            0..=31 | 0xdc00..=0xdfff => None,
            0xd800..=0xdbff => match units.get(i + 1) {
                Some(0xdc00..=0xdfff) => {
                    i += 2;
                    continue;
                }
                _ => None,
            },
            _ => {
                i += 1;
                continue;
            }
        };
        emit(&units[run..i])?;
        match short {
            Some(code) => emit(&[92, code])?,
            None => emit(&unicode_escape(unit))?,
        }
        i += 1;
        run = i;
    }
    emit(&units[run..])?;
    emit(&[34])
}
fn unicode_escape(unit: u16) -> [u16; 6] {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digit = |shift: u16| u16::from(HEX[usize::from((unit >> shift) & 15)]);
    [92, 117, digit(12), digit(8), digit(4), digit(0)]
}

/// JavaScript's `Number(text)`, when that is a non-negative integer.
pub(crate) fn to_integer(units: &[u16]) -> Option<usize> {
    let blank = |unit: &u16| {
        matches!(unit, 9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029
            | 0x202f | 0x205f | 0x3000 | 0xfeff)
    };
    let start = units.iter().position(|unit| !blank(unit));
    let Some(start) = start else {
        return Some(0);
    };
    let end = units.iter().rposition(|unit| !blank(unit))? + 1;
    let text = String::from_utf16(&units[start..end]).ok()?;
    let radix = match text.get(..2) {
        Some("0x" | "0X") => Some(16),
        Some("0o" | "0O") => Some(8),
        Some("0b" | "0B") => Some(2),
        _ => None,
    };
    if let Some(radix) = radix {
        let digits = &text[2..];
        let valid = !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix));
        return valid.then(|| usize::from_str_radix(digits, radix).ok())?;
    }
    // Rust also spells infinity and NaN, in letters this alphabet excludes.
    let decimal = |c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E');
    let value = parse_decimal(text.chars().all(decimal).then_some(&text)?).ok()??;
    // An index past u32 cannot exist, so exactness beyond it does not matter.
    (value.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&value)).then_some(value as usize)
}
/// The value of one hexadecimal digit.
pub(crate) fn hex_digit(code: u16) -> Option<u16> {
    match code {
        48..=57 => Some(code - 48),
        65..=70 => Some(code - 65 + 10),
        97..=102 => Some(code - 97 + 10),
        _ => None,
    }
}

/// ECMAScript number spelling; nonfinite values print `null`, and -0 prints `0`.
pub fn format_number(value: f64) -> String {
    if !value.is_finite() {
        "null".into()
    } else {
        ryu_js::Buffer::new().format(value).to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn surrogate_spelling_and_boundaries() {
        let text = JsString::from_units(vec![0xd800, 0x22, 0xd83d, 0xde00, 10, 0xdc00]);
        assert_eq!(text.to_json(), "\"\\ud800\\\"😀\\n\\udc00\"");
        assert_eq!(text.to_utf8(), Err(CoreError::InvalidUtf16));
        let valid = JsString::from("a😀é");
        assert_eq!(
            (
                valid.utf8_offset(1),
                valid.utf8_offset(2),
                valid.utf8_offset(3),
                valid.utf8_offset(4)
            ),
            (Some(1), None, Some(5), Some(7))
        );
    }
    #[test]
    fn javascript_number_boundaries() {
        for (n, s) in [
            (-0.0, "0"),
            (1e21, "1e+21"),
            (1e-7, "1e-7"),
            (1e-6, "0.000001"),
            (f64::INFINITY, "null"),
        ] {
            assert_eq!(format_number(n), s);
        }
    }
}
