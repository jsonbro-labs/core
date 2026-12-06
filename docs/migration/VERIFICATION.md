# Verification evidence

## Reference and repository setup — 2026-12-06

- Upstream clean `develop`: `4fa38f00ea70917bcb5e467ace4509f5bf44befb`.
  Remote `ls-remote` agrees. Existing checkout reused and tracked source untouched.
- Target `jsonbro-labs/core` private, no remote refs, push permission confirmed by GitHub.
- Local target initially unborn main, untracked user AGENTS.md only. Switched to
  unborn `migration/core-v0`; no main commits created.

## Toolchains

macOS aarch64. Git 2.50.1; gh 2.97.0; rustc 1.93.1; cargo 1.93.1;
rustfmt 1.8.0; clippy 0.1.93; Node v24.2.0; npm 11.3.0; Python 3.14.2;
Codex CLI 0.174.0. Stable toolchain active. `wasm32-unknown-unknown` installed.
No engine build exists yet; target installation is not runtime compatibility evidence.

## Runtime

Native collaboration spawn/message/wait/interrupt tools available, max three
subagents alongside lead. No nested Codex CLI agents. Full filesystem access and
network enabled; approval policy never. App Server stdio supported and local schemas
generated successfully in a temporary directory. CLI resume/exec resume syntax
confirmed with installed help. No global authentication/configuration changes.
Runtime does not expose a numeric context utilisation gauge; persist state proactively.

## Usage monitor

`python3 -m unittest discover -s tools/codex -p 'test_*.py' -v`: 22 passed,
0 failed, 0 skipped. Synthetic windows, reversed/missing windows, additional buckets,
threshold boundaries, spend controls, privacy filtering, stale cache, malformed RPC,
notifications/response IDs, EOF and timeout covered. Live smoke:
`python3 tools/codex/usage.py --json --check` exited 0 with normal state.
Connector reading corroborates live normal mode. Direct ephemeral comparison of backend
account IDs confirmed CLI/App account correspondence (only the boolean was output). Exact account readings, window
resets and timestamps remain in the external cache; no account IDs stored here.
Independent monitor review pending. No engine tests, parity, fuzzing, benchmarks,
WASM build or GitHub Actions results exist yet.
