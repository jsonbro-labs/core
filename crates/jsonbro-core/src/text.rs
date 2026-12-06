use crate::CoreError;
use serde::{Deserialize, Serialize};

/// An owned JavaScript string, including isolated UTF-16 surrogates.
///
/// Serialisation uses code-unit arrays so strict JSON transports remain lossless.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct JsString(Vec<u16>);

impl JsString {
    /// Own a sequence of UTF-16 code units without replacement or validation.
    pub fn from_units(units: Vec<u16>) -> Self {
        Self(units)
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
        let mut out = String::from("\"");
        let mut i = 0;
        while i < self.0.len() {
            let unit = self.0[i];
            match unit {
                34 => out.push_str("\\\""),
                92 => out.push_str("\\\\"),
                8 => out.push_str("\\b"),
                9 => out.push_str("\\t"),
                10 => out.push_str("\\n"),
                12 => out.push_str("\\f"),
                13 => out.push_str("\\r"),
                0..=31 => escape_unit(&mut out, unit),
                0xd800..=0xdbff
                    if self
                        .0
                        .get(i + 1)
                        .is_some_and(|u| (0xdc00..=0xdfff).contains(u)) =>
                {
                    let low = self.0[i + 1];
                    let scalar =
                        0x10000 + ((u32::from(unit) - 0xd800) << 10) + u32::from(low) - 0xdc00;
                    if let Some(ch) = char::from_u32(scalar) {
                        out.push(ch);
                    }
                    i += 1;
                }
                0xd800..=0xdfff => escape_unit(&mut out, unit),
                _ => {
                    if let Some(ch) = char::from_u32(u32::from(unit)) {
                        out.push(ch);
                    }
                }
            }
            i += 1;
        }
        out.push('"');
        out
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
fn escape_unit(out: &mut String, unit: u16) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push_str("\\u");
    for shift in [12, 8, 4, 0] {
        out.push(char::from(HEX[usize::from((unit >> shift) & 15)]));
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
