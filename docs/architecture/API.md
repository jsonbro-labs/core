# Foundation public API and module ownership

Owner: Lead Architect. Initial implemented types: text/error/types/document/value;
raw storage private. Rustdoc is enforced on every public item. MSRV policy1.93:
CI explicitly checks1.93.1 and current stable; lower versions are not promised.
No code publication. MIT initial assumption remains pending human confirmation.

The following signatures are the Lead's feature-module contract. They are **not
exported until implemented and tested**, preventing panicking or success stubs.
Implemented: everything listed.

```rust,ignore
// M1 scanner: Tokenization is {tokens:Vec<Token>, repairs:Vec<Repair>,
// line_starts:Vec<usize>}; original coordinates, including EOF.
pub fn tokenize_utf16(input: &[u16], limits: &Limits) -> Result<Tokenization, CoreError>;

// M1 recovering parser: prepared coordinates explicitly reported by Document.
pub fn parse(input: &str, options: &ParseOptions) -> Result<Document, CoreError>;
pub fn parse_utf16(input: &[u16], options: &ParseOptions) -> Result<Document, CoreError>;
pub fn parse_bytes(input: &[u8], policy: Utf8Policy, options: &ParseOptions) -> Result<Document, CoreError>;

// M2 events -> independent pretty/compact projections.
pub fn format(document: &Document, options: &FormatOptions) -> Result<FormattedDocument, CoreError>;
pub fn minify(document: &Document, max_units: usize) -> Result<JsString, CoreError>;

pub fn project_value(document: &Document) -> Result<Value, CoreError>;

// M2 line-delimited input, requested explicitly.
pub fn parse_records(input: &str, options: &ParseOptions) -> Result<Vec<Record>, CoreError>;
pub fn parse_records_bytes(input: &[u8], policy: Utf8Policy, options: &ParseOptions) -> Result<Vec<Record>, CoreError>;
pub fn parse_records_utf16(input: &[u16], options: &ParseOptions) -> Result<Vec<Record>, CoreError>;

// M3 tree navigation. A node is identified by its zero-based formatted line.
impl FormattedDocument {
    pub fn line_count(&self) -> usize;
    pub fn line(&self, line: usize) -> Result<Line, CoreError>;
    pub fn line_text(&self, line: usize) -> Result<&[u16], CoreError>;
    pub fn tree_node(&self, line: usize) -> Result<TreeNode<'_>, CoreError>;
    pub fn line_for_path(&self, path: &[JsString]) -> Result<Option<usize>, CoreError>;
    pub fn path_for_line(&self, line: usize) -> Result<Vec<JsString>, CoreError>;
    pub fn subtree_text(&self, line: usize) -> Result<JsString, CoreError>;
    pub fn value_text(&self, line: usize) -> Result<JsString, CoreError>;
}
pub fn format_path(path: &[JsString]) -> JsString;
// One per view, owned by the frontend; see folds.rs for its operations.
impl Folds {
    pub fn new(document: &FormattedDocument, closers: ClosingLines) -> Result<Self, CoreError>;
    // Nodes and links on view, without positions; see graph.rs.
    pub fn graph(&self, budget: usize) -> Result<Graph, CoreError>;
}
impl FormattedDocument { pub fn depth_that_fits(&self, budget: usize) -> Result<usize, CoreError>; }

// M4 original-coordinate comparison/application.
pub fn compare(old: &Value, new: &Value, options: &DiffOptions) -> Result<Vec<DiffOperation>, CoreError>;
// A DiffOperation is a path of typed segments and a Change: Added, Removed or Modified.
pub fn apply<'a>(original: &Value, operations: impl IntoIterator<Item = &'a DiffOperation>) -> Result<Value, CoreError>;
// The way from a patched value back to text and tree navigation.
impl Value { pub fn to_document(&self) -> Result<Document, CoreError>; }
impl ValueRef<'_> { pub fn to_value(self) -> Result<Value, CoreError>; }
```

Lead owns foundational files, lib exports, workspace/CI and cross-feature APIs.
M1 scanner implementer may own tokenizer.rs and tokenization result (approved
signature above), its tests; parser implementer later owns parser.rs/strict probe.
No concurrent edits to foundational files. Integration/review by Lead before exports.
Public NodeId is document-local; callers provide its correct owning Document. Bounds
validation cannot detect a same-index ID copied from another document, explicitly
not promised. NodeRef retains its borrowed document. New handles need actual consumer
requirements, not a global ID counter.

Search boundary: R-01 proved unmodified regress0.12.0 has four no-u gi mismatches.
It is **not integrated**. F-SEARCH remains P0. Before M3 implementation, correct and
independently verify legacy canonicalization/classes in a pinned backend, or select
an equivalent demonstrated implementation; preserve exact matching behaviour. Backend
nesting/time/error limits need documented typed resource policy. No ECMAScript subset
or changed matching semantics has been approved. These are implementation tasks,
not ambiguity about what the source does; they do not block parse/repair foundation.
