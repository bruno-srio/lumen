# NEW-001 remediation

Run: `lumen-2026-12-03`

Source: [SECURITY_REAUDIT.md](SECURITY_REAUDIT.md), finding NEW-001. The earlier assessment, remediation, and verification files in this directory were not changed.

This note covers that one finding. LUMEN-01 through LUMEN-05 stay as recorded in the verification. The accepted residuals and the dependency warnings were left as they were.

## Executive summary

| Result | Count |
| --- | --- |
| Reviewed | 1 (NEW-001) |
| Confirmed and fixed | 1 |
| False positive | 0 |
| Already resolved | 0 |
| Left unfixed from this finding | 0 |

A name that arrives on the control connection is now cleaned the same way as a discovery name: control characters are dropped, and at most 64 characters are kept. A name that is only control characters does not replace a name already stored.

## NEW-001 — A control-channel name bypasses the 64-character display cap

**Original severity and confidence:** Low, high.

**Validation result:** CONFIRMED. `LightState::apply_raw` still assigned `self.name = Some(raw.to_string())` before this change. `apply_values` (`get_prop`) and `apply_map` (a `props` notification) both call `apply_raw`. Discovery already used `clean_text` at `MAX_TEXT_CHARS`.

**Root cause:** The control-channel name was stored without the length and control-character filter used for the discovery name. The card title uses that string when the user has no custom name. The socket line is still capped at 8 KB, so the missing filter was a display-name bound, not an unbounded read.

**Changes implemented:**

- [crates/yeelight/src/props.rs](../../../../crates/yeelight/src/props.rs) `apply_raw` now runs the `name` value through `clean_text(raw, MAX_TEXT_CHARS)` from [crates/yeelight/src/limits.rs](../../../../crates/yeelight/src/limits.rs).
- An empty result is ignored, so a message of only newlines does not clear a name that was already accepted. If no name has been stored, the UI still uses the generated fallback in `recompute_name`.

Custom names, discovery parsing, and `devices.json` were not changed.

**Regression tests:**

- `props::tests::control_channel_name_is_capped_like_discovery`
  - A `props` name of 200 characters plus a newline is stored as 64 `n` characters, with no control character.
  - A `get_prop` name of `Kitchen 12` is stored unchanged.
  - A later `props` name that is only a newline leaves `Kitchen 12` in place.

**Test execution:**

Host command, 2026-12-05:

```sh
cargo fmt -p yeelight -- --check && cargo test -p yeelight
```

`cargo fmt` reported no diff. `cargo test -p yeelight` passed: 36 library tests, 9 session tests, 0 doc-tests. The new test is among the 36.

**Remaining concerns:** A peer that is already on the LAN can still choose the 64 characters that remain. This fix does not add authentication. The name is still not written to `devices.json`.
