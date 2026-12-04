//! JSON writing of the engine (CONTRATTO.md §3.1, SPEC §3).
//!
//! Two-space indentation, UTF-8 without BOM, final newline. Numbers: integers
//! without a decimal point; floating values with at most 6 decimals, no
//! trailing zeros, no `-0`, no exponent.

use std::io;

use serde::Serialize;
use serde_json::ser::{Formatter, PrettyFormatter};

/// Writes `value` as the engine writes every JSON file.
///
/// Panics only if `value` cannot be represented as JSON (a map with non-string
/// keys): the engine types never do that.
pub fn to_json_bytes<T: Serialize + ?Sized>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, NsdFormatter::new());
    value
        .serialize(&mut ser)
        .expect("the engine types always serialize to JSON");
    out.push(b'\n');
    out
}

/// Text of a floating value: at most 6 decimals, no trailing zeros, no `-0`,
/// no exponent. Integral values have no decimal point.
pub fn format_number(value: f64) -> String {
    if !value.is_finite() {
        // serde_json writes non-finite values as null before reaching here.
        return "null".to_owned();
    }
    // `{:.6}` rounds the exact binary value and never uses an exponent.
    let mut text = format!("{value:.6}");
    if text.contains('.') {
        let trimmed = text.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(trimmed);
    }
    if text == "-0" {
        text = "0".to_owned();
    }
    text
}

/// `PrettyFormatter` with two spaces, except for floating numbers.
struct NsdFormatter {
    pretty: PrettyFormatter<'static>,
}

impl NsdFormatter {
    fn new() -> Self {
        Self {
            pretty: PrettyFormatter::with_indent(b"  "),
        }
    }
}

impl Formatter for NsdFormatter {
    fn write_f32<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f32) -> io::Result<()> {
        writer.write_all(format_number(f64::from(value)).as_bytes())
    }

    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        writer.write_all(format_number(value).as_bytes())
    }

    fn begin_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.begin_array(writer)
    }

    fn end_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_array(writer)
    }

    fn begin_array_value<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.pretty.begin_array_value(writer, first)
    }

    fn end_array_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_array_value(writer)
    }

    fn begin_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.begin_object(writer)
    }

    fn end_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_object(writer)
    }

    fn begin_object_key<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        self.pretty.begin_object_key(writer, first)
    }

    fn end_object_key<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_object_key(writer)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.begin_object_value(writer)
    }

    fn end_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.pretty.end_object_value(writer)
    }
}

#[cfg(test)]
mod tests {
    use super::{format_number, to_json_bytes};
    use serde_json::json;

    /// M1.3: 0.1+0.2, -0.0, 1e-7, 12.5, 3 -> `0.3`, `0`, `0`, `12.5`, `3`.
    #[test]
    fn m1_3_numbers() {
        let values = [0.1 + 0.2, -0.0, 1e-7, 12.5, 3.0];
        let text: Vec<String> = values.iter().map(|v| format_number(*v)).collect();
        assert_eq!(text, ["0.3", "0", "0", "12.5", "3"]);
        let bytes = to_json_bytes(&values);
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "[\n  0.3,\n  0,\n  0,\n  12.5,\n  3\n]\n"
        );
    }

    #[test]
    fn numbers_at_the_edges() {
        assert_eq!(format_number(-1e-7), "0");
        assert_eq!(format_number(-12.1), "-12.1");
        assert_eq!(format_number(0.0000006), "0.000001");
        // 5e-7 is a little below one half of the last digit in binary.
        assert_eq!(format_number(0.0000005), "0");
        assert_eq!(format_number(1.234_567_4), "1.234567");
        assert_eq!(format_number(1e21), "1000000000000000000000");
        assert_eq!(format_number(-3.0), "-3");
        assert_eq!(format_number(12345.6), "12345.6");
    }

    /// W.7 on the writer: two spaces, no BOM, final newline, integers as such.
    #[test]
    fn layout() {
        let bytes = to_json_bytes(&json!({"a": [1, -2.50], "b": {}, "c": []}));
        assert_ne!(&bytes[..3], b"\xEF\xBB\xBF");
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "{\n  \"a\": [\n    1,\n    -2.5\n  ],\n  \"b\": {},\n  \"c\": []\n}\n"
        );
    }
}
