# E-001 — Prototype behaviour conflicts with the pure JSON engine

Status: **APPROVED by the user on 2026-12-06 in this chat**. Feature IDs:
F-PARSE-001, F-DIFF-001, F-PATCH-001. Reference:
`4fa38f00ea70917bcb5e467ace4509f5bf44befb`.

## Reproduced behaviour

1. Parsing `{"__proto__":{"marker":42}}` through original ValueSink yields no
   own keys, and a local prototype containing marker42. PrettySink still prints
   the `__proto__` property. `parse-sink.ts:33,92–94` creates {} and assigns keys.
2. Comparing `{}` against a strict JSON value
   `{"__proto__":{"oraclePrototypeMarker":42}}` emits an added operation with
   path `["__proto__","oraclePrototypeMarker"]`. Applying it returns an own-key
   empty object **and changes global Object.prototype.oraclePrototypeMarker to42**.
   `diff.ts:218–238,546–555,664–682` use inherited lookup and `in`.
3. Comparing `{"toString":1}` to `{}` produces modified, with newValue a native
   JavaScript function inherited from Object.prototype, rather than a removed key.
   A plain JSON transport silently omits this function. The oracle uses type tags.

Committed reproducible inputs and direct-upstream golden evidence:
`tests/fixtures/parse/prototype-value-sink.json`,
`tests/fixtures/patch/prototype-pollution.json`,
`tests/fixtures/patch/inherited-name.json`, with corresponding tests/golden paths.
`npm test --prefix tools/oracle` asserts prototype mutation only in a disposable
child process and confirms it does not contaminate the parent or next case.
These are local reference experiments; no changes made/pushed to upstream.

## Proposed decision for approval

Use **own JSON properties only** in the Rust value projection, diff and patch.
Treat `__proto__`, `constructor`, `prototype`, `toString` and every other key as
ordinary data names. Parsing preserves `__proto__` as data; no prototype chain,
inherited functions or global mutation enters the engine. Patch paths remain
validated typed data. Keep ordinary duplicate/source-order/number/array semantics.

Concrete outcomes after approval:

| Trigger | Pinned upstream | Proposed Rust |
|---|---|---|
| parse `{"__proto__":{"marker":42}}` | own value `{}`, custom local prototype | own value `{"__proto__":{"marker":42}}` |
| diff `{}` -> strict `{"__proto__":{"marker":42}}` | nested add through inherited prototype | ordinary add of key `__proto__` with object value |
| apply that diff | own result `{}`, global prototype mutated | result contains ordinary `__proto__` property; no external state |
| diff `{"toString":1}` -> `{}` | modified to native function | removed own key |

This is the Lead's recommended exception to behavioural parity. Record it as an
accepted deviation only after explicit human approval. Keep original goldens intact;
attach separate approved-expectation fixtures and metadata, not silent rewrites.
No change is proposed to identity-array reorder/append or same-anchor patch ordering.

## Why execution stops here

[CHARTER Section2.2](CHARTER.md) says “User-visible deviations require escalation
unless the human has already explicitly approved them.” Section9 includes
“User-visible behavioural deviations.” The same mandate forbids global mutable
application state and requires typed robust handling of untrusted data. The observed
behaviour touches API value/diff/patch semantics, so approving an internal Rust map
choice alone cannot authorise this exception. No engine API should silently settle it.

All safe Phase1 analysis/oracle evidence is checkpointed. Resume after the human
accepts this proposal or supplies a specific compatible policy; do not implement a
new policy by assumption. This is a semantic escalation, not a usage-limit pause.

## Separate delivery prerequisite (not an engine decision)

The target was initially empty with no main ref. Authorised push of migration/core-v0
caused GitHub to select it as the initial default branch. No settings were changed.
A final PR into main needs a base branch; charter forbids direct main commits.
Before delivery, seek explicit permission for a concrete minimal main baseline or
have the human establish it. Do not silently push migration history to main or change
default-branch settings. This does not block the analysis or E-001 decision.

## Approval — 2026-12-06

Human response: “i approve the recommended deviation. you can proceed.”
Scope: recommended own-property semantics described above, including retaining all
prototype-sensitive names as ordinary data in the value projection, diff and patch.
No approval is inferred for unrelated reference quirks. Preserve the pinned original
goldens; approved Rust expectations will be maintained separately with E-001 metadata.
Execution may resume after a fresh usage check; E-001 is no longer a blocking gate.
