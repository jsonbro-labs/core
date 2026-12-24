//! Line-delimited JSON, as an explicitly requested input mode.

use crate::bounds::{check_limit, copy_units, push};
use crate::parser::{decode, encode_input, parse_in, Workspace};
use crate::{CoreError, Document, ParseOptions, Resource, Utf8Policy};

/// One non-blank line of a line-delimited input.
#[derive(Debug, Clone)]
pub struct Record {
    /// UTF-16 offset of the record's line in the whole input.
    pub offset: usize,
    /// One-based line number in the whole input, counting blank lines.
    pub line: usize,
    /// The record itself; its spans and repairs are relative to the line.
    pub document: Document,
}

/// Parse every non-blank line as its own document.
///
/// Lines are separated by LF, and one trailing CR is removed from each. A fault
/// stays inside its record. Input, node and repair limits cover all records
/// together; depth and token limits apply to each one. A byte order mark is content
/// here, as in [`parse`](crate::parse); [`parse_records_bytes`] removes it.
///
/// ```
/// use jsonbro_core::{parse_records, ParseOptions};
///
/// let records = parse_records("{\"a\": 1}\n\n{a: 2}\n", &ParseOptions::default())?;
/// let lines: Vec<_> = records.iter().map(|record| record.line).collect();
/// assert_eq!(lines, [1, 3]);
/// assert!(records[0].document.repairs().is_empty());
/// assert_eq!(records[1].document.repairs().len(), 1);
/// # Ok::<(), jsonbro_core::CoreError>(())
/// ```
pub fn parse_records(input: &str, options: &ParseOptions) -> Result<Vec<Record>, CoreError> {
    parse_records_utf16(&encode_input(input, &options.limits)?, options)
}

/// Decode UTF-8 as [`parse_bytes`](crate::parse_bytes) does, then parse records.
///
/// Record offsets address the decoded text, without its byte order mark.
pub fn parse_records_bytes(
    input: &[u8],
    policy: Utf8Policy,
    options: &ParseOptions,
) -> Result<Vec<Record>, CoreError> {
    parse_records(&decode(input, policy)?, options)
}

/// UTF-16 form of [`parse_records`].
pub fn parse_records_utf16(
    input: &[u16],
    options: &ParseOptions,
) -> Result<Vec<Record>, CoreError> {
    check_limit(Resource::Input, options.limits.max_input_units, input.len())?;
    let mut records = Vec::new();
    let mut workspace = Workspace::default();
    let limits = &options.limits;
    let (mut offset, mut nodes, mut repairs) = (0, 0, 0);
    for (index, line) in input.split(|&unit| unit == 10).enumerate() {
        let text = line.strip_suffix(&[13]).unwrap_or(line);
        if !text.iter().all(|unit| matches!(unit, 9 | 13 | 32)) {
            let record = Record {
                offset,
                line: index + 1,
                document: parse_in(&mut workspace, copy_units(text)?, options)?,
            };
            nodes += record.document.node_count();
            check_limit(Resource::Nodes, limits.max_nodes, nodes)?;
            repairs += record.document.repairs().len();
            check_limit(Resource::Repairs, limits.max_repairs, repairs)?;
            push(&mut records, record)?;
        }
        offset += line.len() + 1;
    }
    Ok(records)
}
