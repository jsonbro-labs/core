# A-01 — Analyst A: parsing, repair, formatting, search, input

Reference: upstream `develop` SHA `4fa38f00ea70917bcb5e467ace4509f5bf44befb`,
read-only sibling `../JSONBro`. Source references below are relative to that checkout.
Analysis only: no Rust implementation, public API decision, approved deviation, or
parity claim. Lead owns consolidation and scope approval. Usage gate was normal
before focused verification; numerical usage remains outside tracked records.

## Source map and proposed boundaries

| Source | Classification | Migration boundary / priority |
|---|---|---|
| `src/webview/engine/tokenizer.ts:17–466` | Core | F-PARSE-001 P0 tokens, UTF-16 spans, decoded scalars, trivia and lexical repairs |
| `src/webview/engine/recovering-parser.ts:15–645` | Core | F-PARSE-001/F-REPAIR-001 P0 iterative recovery/events, escaped document probe |
| `src/webview/engine/diagnostics.ts:10–117` | Core | F-REPAIR-001 P0 exact kinds/severity/message/order, positions and structural flag |
| `src/webview/engine/parse-sink.ts:10–107` | Core | Event sink P0; distinguish value projection from formatted document |
| `src/webview/engine/pretty-sink.ts:14–179` | Core | F-FORMAT-001 P0 formatted text and line metadata; replace mutable module indent cache with owned state |
| `src/webview/engine/text-store.ts:13–178` | Core | Chunk-compatible text/query behavior P0; exact chunk sizing/transport representation P1 |
| `src/webview/engine/document-search.ts:19–165` | Core | F-SEARCH-001 P0 line/scoped plain and JS regex behavior, cap |
| `src/webview/formatter.ts:75–165` | Mixed | `lineSpans` and string-end classifier are pure shared search dependencies, P0; names should become typed token classes |
| `src/webview/formatter.ts:26–73,167–211` | Frontend | HTML/color/gutter/fold controls/painting and global line-number setting out |
| `src/webview/json-parser.ts:10–73` | Mixed | Parse status semantics P0; bullet-list presentation/error summary adapter P1 |
| `src/webview/views/format-view.ts:307–409` | Mixed | Trim/empty suppression and frontend dispatch explain entry-point differences; DOM/history/busy state out |
| `src/webview/worker/client.ts:256–259` | Mixed | `formatHere` is pure parse-to-pretty orchestration P0; fetch/worker transport out |
| `src/webview/worker/document-worker.ts:42–114` | Mixed | UTF-8 decode policy as input-adapter contract; worker/transfer/progress out |
| `src/webview-provider.ts:14–20,162–195,234–245`; `src/settings.ts:12–48` | Frontend | Extension filters, files, VS Code configuration out; expose portable processing options |

No dedicated minification API or JSONL/NDJSON record parser exists anywhere in
upstream `src` at this SHA (`rg -i 'minif|jsonl|ndjson' src`). Do not invent parity
targets. F-INPUT-001 is still a P0 candidate requiring lead/human scope resolution:
extension acceptance is implemented, multiple-record preservation is not.

## F-PARSE-001 — inputs, outputs, recovery machine

`parseJson(CharSource)` returns `{value, diagnostics, structurallyRepaired, lines}`
through ValueSink (`recovering-parser.ts:37–59`). `parseInto(source,sink)` shares the
same parser and returns sink-specific `value`. `CharSource` exposes UTF-16 length,
`charCodeAt`, `slice` (`tokenizer.ts:47–51`); escaped probing additionally assumes a
meaningful `toString()` despite its absence from that interface (parser:102).
Tokens have kind/start/end and optional decoded value/text/bare (tokenizer:17–39).
Token ends are exclusive. Punctuation is `{ } [ ] : ,`; no EOF span length.

Lexical rules (`tokenizer.ts:134–249,258–435`):

- Only space, tab, CR and LF are whitespace. LF alone adds a line start; CR is
  skipped without a new line. `//` ends at LF; `/* */` spans LF and may end at EOF.
  Comments produce `comment/info`; unclosed comment has a distinct message.
- Single/double quotes decode strings. Single quote emits `single-quotes/info`
  at opener. A raw LF closes the string before LF with warning; EOF closes there.
  Raw CR/tab/control code units inside strings are accepted silently.
- Escapes `n,t,r,b,f,/,\\,",'` decode normally. Exactly four valid hex digits after
  `u` become **one UTF-16 code unit**, with no surrogate validation. Incomplete
  `\\u` becomes `u`, leaves following characters to scan, and warns over the two
  escape characters. Unknown escape removes the backslash silently (`C:\\path`
  becomes `C:path`). Escaped LF is removed and updates line map; escaped CR remains
  CR. Backslash at EOF produces no character, then unterminated-string warning.
- Number token starts with digit, `-`, `+`, `.`; body greedily includes only digits,
  `.`, `+`, `-`, `e`, `E`. Convert whole token using JS `Number`; nonfinite becomes
  null with `number-format/warning`. Leading plus and leading/trailing decimal dot
  produce info. Leading zero forms such as `01`, precision loss and `1.0` normalize
  silently. `1-2` is one bad number; `0x10` splits into 0 then bare word `x10`.
- Word starts are ASCII letters, `_`, `$`, or **any code unit >127**; continuation
  also allows ASCII digits. Thus Unicode whitespace and BOM are words, not trivia.
  `true,false,null` decode; `True,False,None,undefined` become true,false,null,null
  with `python-literal/info`; `NaN,Infinity` become null with `number-format/info`.
  Unknown words are bare strings. Other unknown single code units are literal null
  with text and no lexical diagnostic; their parser context determines complaints.

Parser uses explicit stack and states value/key/separator (parser:25–35,272–473):

- Containers push frames; objects track seen keys. Closers close the innermost
  frame even if wrong kind, reporting mismatched-bracket. Unmatched closers are
  ignored with unexpected-token. EOF synthesizes closers from inner to outer.
- Keys may be string, number or literal. Actual key conversion is
  `String(token.value ?? token.text ?? '')` (388): `True` key becomes `true`, but
  `None`, `undefined`, `NaN` keys retain token text because decoded value is null.
  Bare and numeric keys emit unquoted-key/info. JSON keyword keys need no such
  diagnostic. Missing colon inserts it without consuming lookahead.
- Value state reads scalars/containers, skips colon/comma with warning, reads bare
  words as string with unquoted-key/warning. Missing comma inserts separator at
  next token start without consuming it. Object key lacking value at closer/EOF
  gets null. Recovery is not a general intent inference: `{a, b:2}` becomes
  `{"a":"b","2":null}`; preserve exact machine behavior in goldens.
- Trailing commas are accepted silently. `trailing-comma` exists as a type but has
  **no report call**. Extra object commas emit unexpected-token/info; extra array
  commas emit unexpected-token/warning. Both are structurally repaired by kind.
- Empty/trivia-only input becomes null with empty-document/error at EOF. Punctuation
  without any value becomes null with missing-value/error after token warnings.
  Scalars are valid roots. After a completed root, normal next token causes one
  trailing-content/error then early return; line map may cover only scanned prefix.
- Root-level comma is an important exception: separator consumes it before checking
  root completion. `1,2` returns 1 with **zero diagnostics**. `1,{"a":2}` returns 1
  in ValueSink but PrettySink emits `1{\n  "a": 2\n}` with zero diagnostics. The
  parser's “always produces a document” comment does not imply valid JSON output.

Escaped JSON preprocessing (parser:69–205): probe only nonempty inputs of at most
16 Mi UTF-16 code units, require a `\\"` somewhere and failure of strict JSON.parse
on original, decode entire text as a JSON string body, then use decoded form only
if strict JSON.parse succeeds. Valid originals (including JSON string roots) remain
unchanged. Unknown escapes remove slash, trailing slash stays, invalid unicode
escape becomes `u`. Successful decode prepends escaped-quotes/info at offset=0,
length=0,line=1,column=1. All other spans/line map refer to **decoded text**, not
original raw input; there is no remapping. Size cutoff affects behavior.

## F-REPAIR-001 — exact diagnostics contract

Each diagnostic has kind, severity, reader message, offset, length, 1-based line and
column (`diagnostics.ts:33–44`). Despite comment saying “byte offset,” all arithmetic
uses JavaScript UTF-16 string indices. Example `{"😀":1 foo:2}` has missing-comma
offset=8,column=9, not UTF-8 byte offset. Line starts are `[0]` plus each scanned LF
offset+1, binary-searched (`diagnostics.ts:79–117`). CRLF counts one LF; CR alone none.
EOF insertions often have default length=1 even past source end. Do not clamp spans
silently. Tokenizer.report default length=1 (tokenizer:123–132).

Diagnostics are stable-sorted by ascending offset (`parser:241–252`); same-offset
order is emission order (including lexical lookahead before parser repair). EOF
unclosed reports sort back to opening offsets. Escaped-quotes is prepended after
sort. Structural flag is **kind membership**, not severity (`diagnostics:52–70`):
missing-comma, missing-colon, missing-value, unterminated-string,
unclosed-container, mismatched-bracket, unexpected-token, trailing-content,
empty-document. A warning duplicate-key or number-format is nonstructural.

| Kind | Severity / exact span rule | Source of message template |
|---|---|---|
| single-quotes | info / opener length1 | tokenizer:166–173 |
| comment | info / complete skipped range, LF excluded for line comment | tokenizer:220–249 |
| python-literal | info / word range | tokenizer:90–101,420–430 |
| number-format | info keyword or changed notation, warning nonfinite / full token | tokenizer:384–405,420–430 |
| unquoted-key | info object bare/numeric key; warning bare value / full token | parser:327–340,369–385 |
| duplicate-key | warning / later key token | parser:387–399 |
| escaped-quotes | info / 0,0,1,1 | parser:46–55,119 |
| trailing-comma | never emitted | declared diagnostics:17 only |
| unterminated-string | warning / opening quote through before LF or EOF | tokenizer:285–308 |
| missing-comma | warning / next item start length1 | parser:465–471 |
| missing-colon | warning / lookahead start length1 | parser:477–489 |
| missing-value | warning pending object / closer or EOF length1; error no root / EOF length1 | parser:548–557,584–593 |
| unclosed-container | warning / opener length1; message references opener line | parser:567–581 |
| mismatched-bracket | warning / incorrect closer length1 | parser:535–545 |
| unexpected-token | warning misplaced value/key punctuation or unmatched closer; info extra object comma | parser:342–353,409–428,525–532,610–618 |
| unexpected-token | warning invalid unicode escape / backslash offset length2 | tokenizer:346–353 |
| trailing-content | error / first ignored token, min length1; rest not scanned | parser:450–460 |
| empty-document | error / EOF length1 | parser:226–234 |

Message strings are observable oracle fields; port the referenced literals exactly,
including punctuation, JS number interpolation and escaped property-name text.
`JSONParser.parseWithStatus` calls first warning/error `originalError`, even when
nonstructural (`json-parser.ts:35–46`); its comment “first structural” is inaccurate.
`getParseErrorMessage` filters non-info, includes first 8 bullet lines, then a count
of remaining; fallback `Invalid JSON[: original.message]` (55–71). This is P1 adapter
presentation, separate from P0 structured diagnostic semantics.

## JS value fidelity and F-FORMAT-001

ValueSink (`parse-sink.ts:22–95`) creates ordinary `{}` objects, ordinary arrays,
stores property by assignment and keeps only first root. Duplicate keys overwrite
without moving original property position. JS enumeration puts canonical integer
index keys ascending before insertion-ordered other strings. `__proto__` assignment
to object/array/null alters that result object's prototype; scalar assignment may
be ignored. It is not an own key; `constructor`/`prototype` are ordinary own keys.
This mutates the created object, not global Object.prototype. JSON.stringify oracle
projection loses prototype and negative zero information; inspect tagged scalars,
own entries and prototype-sensitive behavior explicitly before defining Rust API.

Numbers are IEEE binary64: 9007199254740993 becomes 9007199254740992. `-0` stays
negative zero in parsed value (`Object.is` confirmed), prints `0`. No original number
lexeme survives in token value or formatted text (source offsets still allow slice).
`1.0` and `1` both print `1`; `1e400` null/warning; Infinity/NaN null/info.
`-Infinity` tokenizes `-` and `Infinity`, producing number warning, keyword info,
trailing-content/error. Output uses JS String(number): `1e21`→`1e+21`,
`1e-7`→`1e-7`, `1e-6`→`0.000001`; Rust shortest formatting alone may differ.

PrettySink is a separate **event projection**, never stringify of parsed value
(`pretty-sink.ts:58–101,114–179`). It preserves **all duplicate entries** and **source
key order**, including integer keys and `__proto__`, even though duplicate diagnostic
says “later value wins.” Standard indentation defaults 2 spaces; options accept
number without validation; extension settings clamp to 1..8 (`settings:30,74–75`),
package declares number, not integer. Nonempty container uses LF before each item
and closer; empty `{}`/`[]` remain inline; `: ` always has a space. No final LF.
Indent=0 still emits line breaks and colon spaces, so it is **not minification**.
Malformed root sequence exception above can concatenate root containers incorrectly.

Strings use JSON.stringify: normalize escapes, retain ordinary Unicode/astral pairs
as text, escape lone surrogates as lowercase `\\ud800`/`\\udc00`, preserve arbitrary
UTF-16 code-unit values internally. `String` in Rust cannot represent isolated
surrogates; this requires an explicit representation/serialization decision.
UTF-8 invalid bytes are outside string parser's contract. File worker TextDecoder
uses default replacement decoding with streaming carry and strips a UTF-8 BOM
(`document-worker:45–68`); host diff uses Buffer utf8 conversion (`provider:245`).
Raw string BOM is parsed as a bare string and trailing-content; textarea trim strips
it. These entry points intentionally must be distinguished in oracle fixtures.

TextStore (`text-store.ts:13–178`) uses 1 Mi code-unit flush threshold (append can
produce much larger chunks); length/offset/slice are UTF-16. Slice clamps start/end,
returns empty when reversed; charCodeAt out of range NaN. from/fromChunks and sealed
parser path work across boundaries. Unsealed `append('abc');charCodeAt(0)` throws
TypeError: flushIfPendingCovers uses strict `>`; tested/documented as upstream defect,
not an API behavior to promise. No parser document/depth cap exists. Parser is
iterative; upstream test formats 20,000 nested arrays; output indentation can grow
quadratically with depth and mutable INDENTS cache retains growth. Resource limits
are needed by charter but must be explicit, with deviation review where observable.

## F-SEARCH-001 — formatted spelling and JS regex

Input `{text:TextStore,lines:LineTable}`, term and optional matchCase=false,
regex=false,scope='all'; returns `{matches:[{line,start,end}],truncated}`. Lines are
0-based and columns UTF-16, half-open. Empty term returns no matches before pattern
compile. Every line searched independently; no cross-line match (`document-search:
65–100`). Search runs over **encoded formatted text**, including quotes/escapes,
punctuation/indent under all scope, not decoded values or gutters. `a\\nb` matches
that encoded spelling, actual LF term does not.

Plain search uses JS toLowerCase on term and subject unless case-sensitive, then
indexOf from end of previous nonoverlapping match (117–127). Unicode lowercase
expansion such as `İ` changes code-unit length, so returned indices can be displaced
relative to original text; Rust Unicode folding is not equivalent.
Regex is JS `new RegExp(term,'g'|'gi')`, **no `u`/`m`/`s`** (102–109), supports JS
lookaround/backreferences and code-unit matching. Reset lastIndex per line; skip
zero-length matches and advance lastIndex by one code unit; return nonempty matches
only (130–144). Invalid compile throws InvalidPatternError with JS engine message.
Rust regex crate alone cannot provide this complete contract. No regex time limit.

Scoped search filters whole match range to containment in one lineSpans token
(`document-search:153–165`; `formatter:104–165`). Key span includes quotes and is
identified by following optional whitespace plus colon. Value allows string,
number,boolean,null tokens, including string quotes. Container punctuation is not
a value token. Matches crossing token/punctuation boundaries are excluded in scoped
mode. Matching first locates all ranges for a line, then scope filters; there is no
early per-line allocation cap. MATCH_LIMIT=50,000; exactly 50,000th result returns
truncated=true even if no further hit exists (45,91–95).

## F-INPUT-001 — actual entry-point behavior

File extensions `.json/.jsonl/.ndjson/.txt` are accepted in package menus and file
picker but filenames never select a parser (`provider:14–20,162–195`; worker:79–94).
`{"a":1}\n{"b":2}` yields first object, trailing-content/error at second `{`
(offset8; CRLF variant offset9). No array wrapping, per-line recovery, record count,
blank-line policy or JSONL-specific output exists. Array elements separated by LF
inside brackets instead get missing-comma repairs. Treat a new JSONL records mode
as a proposed enhancement requiring lead/human resolution, not demonstrated parity.

Textarea path trims whole input, and empty after trim resets UI rather than calling
parser (`format-view:318–323`). Direct string/worker file paths do not trim. File
path streams decode bytes to TextStore then single-root parse; this is chunked input
assembly, **not incremental streaming parsing**. Worker availability/maxInlineSize
changes dispatch only; default threshold 2 Mi code units (`settings:20`). File I/O,
workers, upload URLs and histories remain adapters; processing needs explicit input
strings/bytes and decoding policy. No actual minify command found; compact serialize
would be new P1 API with separately specified duplicate/order/number behavior.

## Evidence, discrepancies, fixtures and next action

Executed four upstream node suites with `npm test -- --runInBand --selectProjects
node --runTestsByPath src/webview/__tests__/{tokenizer,json-parser,formatter,document-model}.test.ts`:
**4 suites passed; 168 passed, 0 failed, 0 skipped**. Includes 20k nested-format
test and large 20k-row format under upstream's 10s guard; this is not a benchmark.
20 separate ephemeral Node runtime assertions passed, 0 failed/skipped: large ints,
-0, nonfinite, silent trailing comma, root comma anomaly, duplicate/value/pretty
split, key order/prototype, BOM, JSONL, UTF-16 offsets/surrogate, encoded search,
zero-width regex and exact cap. Exploratory probes also covered repair order,
escaped preprocessing, CRLF and unsealed TextStore defect; not counted as tests.
Focused DOM search integration command `npm test -- --runInBand --selectProjects
dom --runTestsByPath src/webview/__tests__/dom/find-widget.test.ts` also passed:
**1 suite, 18 passed, 0 failed, 0 skipped**. Total explicitly rerun here:
**5 Jest suites / 186 tests, plus 20 runtime assertions; no failures/skips**.
No engine implementation or independent verification performed by Analyst A.

Relevant existing tests: `json-parser.test.ts:24–439` recovery/scalars,
`:441–559` strings/escaped-doc/comments, `:561–616` diagnostics/ordering/duplicates,
`:627–719` status; `tokenizer.test.ts:24–156` lexical rules/positions;
`document-model.test.ts:12–164` TextStore, PrettySink, metadata/deep/large;
`formatter.test.ts:22–75` lineSpans. DOM `find-widget.test.ts:161–243` covers case,
scopes, regex errors and gutter exclusion. No direct engine search suite exists.

Proposed source-observation discrepancies for central register (not Rust parity
failures; Lead assigns final A–E classes): A-PARSE-01 UTF-16 “byte” label;
A-PARSE-02 event/value duplicate/order/prototype divergence; A-PARSE-03 root-comma
silent multiple roots and invalid pretty output; A-PARSE-04 declared unused
trailing-comma diagnostic; A-PARSE-05 escaped-input spans target decoded text;
A-INPUT-01 JSONL extension acceptance without record semantics; A-SEARCH-01 lowercase
expansion displaces columns; A-SEARCH-02 exact cap marked truncated/per-line unbounded
range accumulation; A-TEXT-01 unsealed first-character throw. Preserve by default
and record any approved correction separately.

`tests/fixtures/analysis-a.json` supplies 51 small operation/input/config cases only,
without generated expectations. Lead should run pinned oracle and approve outputs.
Add generated bounded cases externally for deep nesting, 16 Mi escaped probe
boundary, number rounding/exponent boundaries, 50k search caps, chunk splits inside
surrogate pairs/UTF-8 sequences, and encoded-vs-decoded source positions. Golden
transport must preserve lone UTF-16 units and signed zero, distinguish own/prototype
projection, and compare pretty output independently of parsed value. Do not use
Rust output to regenerate expected data.

Open decisions: exact JS regex compatibility backend/bounded policy; Rust string
representation for lone surrogates; JS number serialization; compatibility exposure
of ValueSink prototype behavior; JSONL actual supported contract vs new records API;
explicit resource limits and entry-point trim/BOM/invalid-byte policies. No user-
visible deviation has been authorized by this report. Recommended next action:
Lead consolidates, captures oracle expectations and finalizes fidelity/scope gate
before foundational API implementation.
