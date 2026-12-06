# Usage monitor

Python standard library only (Python 3.9+ with IANA timezone data). Uses installed
`codex app-server --listen stdio://`, initialise/initialised handshake and
`account/rateLimits/read`. No inference, credential-file reads, resets or purchases.
Protocol checked against Codex 0.174.0 using `generate-json-schema` and
[official App Server documentation](https://developers.openai.com/codex/app-server).

```sh
python3 tools/codex/usage.py
python3 tools/codex/usage.py --json
python3 tools/codex/usage.py --check
python3 -m unittest discover -s tools/codex -p 'test_*.py' -v
```

`--check` returns 0 normal (<75%), 10 conservative (75–84%), 20 checkpoint
(85–89%), 30 stop (>=90% or explicit backend prohibition), 40 unavailable/invalid.
Without `--check`, valid readings return 0; unavailable readings return 40.
The highest consumption across all reported buckets governs. Windows are identified
by duration, never primary/secondary labels. Missing windows/reset times stay null.
Unknown-duration windows still count. Backend spending/reached signals take priority. The installed protocol requires
affirmative ordinaryUsageAllowed permission; null/absent permission is unavailable.
Backend and schema errors never use cache fallback; explicit rate-limit errors
return stop. Only an explicit TransportError (timeout, closed transport, or missing
executable) may use the requested cache fallback. Malformed results cannot clear
a backend refusal even if other fields in that result are invalid.
Invalid numeric fields fail closed. Private account IDs and credit details are dropped.

The subprocess has a 30-second deadline and is terminated/reaped after every query.
No global configuration changes. Uses current installed client's account/provider;
revalidate account correspondence if changing provider, account or execution host.
Never fall back silently to another account. Backend errors are sanitised.

Sanitised snapshots are cached outside the repository at
`$XDG_CACHE_HOME/jsonbro-codex/usage.json`, falling back to
`~/Library/Caches/jsonbro-codex/usage.json` on macOS and
`~/.cache/jsonbro-codex/usage.json` otherwise. Do not commit snapshots or account IDs.
`--allow-cache` explicitly permits a temporary sequential fallback, adds five
percentage points, disallows parallel dispatch and enforces conservative operation
past five minutes. Snapshots older than ten minutes are rejected. Default: live only.
A cached reading never constitutes permission for new parallel work.

Tests use pipes and mocked responses; ordinary CI must not query a live account.
If unavailable: inspect client version/protocol, then request a fresh human `/status`
reading; never run `/status` as a shell command. Follow CHARTER Sections 11.5–11.6.
