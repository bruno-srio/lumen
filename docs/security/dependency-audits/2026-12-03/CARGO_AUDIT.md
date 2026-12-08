# Cargo audit record

This file records one `cargo audit` execution. It does not change dependencies, and it does not mean the dependency tree is safer than it was before the record existed.

The original scanner text is in [cargo-audit-output.txt](cargo-audit-output.txt).

## 1. Audit metadata

| Field | Value |
| --- | --- |
| Execution date | 2026-12-03 |
| Command | `cargo audit` |
| Exit code | 0, as recorded by the terminal snapshot |
| Cargo audit version | 0.23.0 (`cargo audit --version` on this machine after the scan) |
| Rust version | rustc 1.99.1 (58cf8f9c3 2026-10-13) |
| Cargo version | cargo 1.99.1 (5f94df478 2026-08-27) |
| Git commit | `4399e374c81ae24ee591466a2d254f9def43649e` |
| Advisory database | 1597 advisories loaded from `/home/bruno/.cargo/advisory-db` |
| Lockfile scope | 174 crate dependencies in `Cargo.lock` |
| Warnings reported | 5 |
| Unmaintained | 3 |
| Unsound | 1 |
| Yanked | 1 |
| Vulnerability errors | 0 |

The scanner printed `warning: 5 allowed warnings found` and exited 0. In cargo audit 0.23 these five results are warnings, not denied vulnerabilities. The command output does not contain a clock time. The terminal snapshot that held it was written at 20:47 UTC on 2026-12-03.

This is the first dependency-audit record in the repository. There is no earlier scan here to compare.

## 2. Executive summary

Cargo audit reported no vulnerability advisories. It reported three informational "unmaintained" advisories for standalone zbus crates, one informational "unsound" advisory for `gettext-rs`, and one yanked-crate warning for `pin-project-lite` 0.2.17.

None of the five has been remediated. No dependency manifest or lockfile was changed for this record.

`gettext-rs` is the finding with a direct call site and a published patched release (`0.8.0`). Lumen calls `setlocale` once, on the main thread, before it starts GTK or the Tokio runtime. That call is the function the advisory names. A concurrent environment race is not visible in that startup order. The function is still the unsound safe API the advisory describes.

The three zbus crates have no patched release. They are transitive through `ashpd` and `zbus` 5, which Lumen uses for the background portal and global shortcuts. The advisories say the crates were merged into `zbus` 6. They do not describe a defect in the current code.

`pin-project-lite` 0.2.17 is yanked. The scan did not attach a RustSec id. Upstream 0.2.19, published 2026-12-02, is the current non-yanked 0.2 release and says 0.2.17 was yanked for parser bugs fixed there, including one that can violate the pin drop guarantee when a type uses `project_replace` and `PinnedDrop` together. None of the locked dependents that were searched contain both of those in the same source file. That search does not by itself prove every expanded macro is unaffected.

## 3. Summary table

| Advisory | Crate | Installed | Class | Direct | Patched version in the advisory | Status |
| --- | --- | --- | --- | --- | --- | --- |
| RUSTSEC-2026-0371 | zbus_names | 4.3.5 | Unmaintained (informational) | No | None | OPEN |
| RUSTSEC-2026-0370 | zvariant | 5.15.1 | Unmaintained (informational) | No | None | OPEN |
| RUSTSEC-2026-0372 | zvariant_derive | 5.15.1 | Unmaintained (informational) | No | None | OPEN |
| RUSTSEC-2026-0244 | gettext-rs | 0.7.7 | Unsound (informational) | Yes | `>= 0.8.0` | PATCH AVAILABLE |
| none in the scan | pin-project-lite | 0.2.17 | Yanked crate | No | not stated by the scan; 0.2.19 is the current non-yanked 0.2 release on crates.io | PATCH AVAILABLE |

No CVSS score is present in the scan or in the RustSec advisory files for these ids. This record does not invent one.

## 4. Detailed analysis

### RUSTSEC-2026-0371 - zbus_names

**Classification:**

Unmaintained dependency. The RustSec advisory sets `informational = "unmaintained"`. It is not a vulnerability advisory.

**Affected dependency:**

- Crate: `zbus_names`
- Installed version: 4.3.5
- Direct or transitive: transitive
- Dependency chain: `lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 → `zbus_names` 4.3.5. The same version is also a dependency of `zbus_macros` 5.19.0, which `zbus` uses as a proc-macro.

**Advisory details:**

RustSec title: `` `zbus_names` is unmaintained ``. Advisory date: 2026-10-16. The crate is no longer maintained as a standalone package. Its types were merged into `zbus` 6.0.0 as the `names` module. The advisory's patched version list is empty. Cargo audit reports `No fixed upgrade is available!`

**Potential impact on Lumen:**

This is an upstream maintenance advisory, not a demonstrated vulnerability in Lumen. The crate is compiled into Lumen because `ashpd` talks to the XDG desktop portals over the session bus. Lumen uses that path for the background portal and global shortcuts (`src/portals.rs`). No defect, affected function, or attack steps are stated in the advisory. Future fixes to this code, if any are needed, will not be published as a newer `zbus_names` 4.x release.

**Severity:**

Informational (unmaintained). No CVSS score is published on the advisory.

**Current status:**

OPEN. No patched crate version exists, and the installed version is unchanged.

**Recommended remediation:**

Move to a `zbus` 6 line through an `ashpd` release that depends on it, so `zbus_names` is no longer a separate crate. Bumping `zbus_names` by itself cannot clear the advisory, because the advisory lists no patched versions. That upgrade is a separate development task: it can change portal APIs and has not been tried here.

**Additional considerations:**

`zbus_names` 4.3.5 also depends on `zvariant` 5.15.1, which has its own unmaintained advisory below. Clearing one without the other leaves the scan failing.

**References:**

- https://rustsec.org/advisories/RUSTSEC-2026-0371
- https://github.com/z-galaxy/zbus/issues/2043
- Local advisory file used for the text above: `~/.cargo/advisory-db/crates/zbus_names/RUSTSEC-2026-0371.md`

### RUSTSEC-2026-0370 - zvariant

**Classification:**

Unmaintained dependency. The RustSec advisory sets `informational = "unmaintained"`. It is not a vulnerability advisory.

**Affected dependency:**

- Crate: `zvariant`
- Installed version: 5.15.1
- Direct or transitive: transitive
- Dependency chain: `lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 → `zvariant` 5.15.1. The same version is also pulled in by `zbus_macros` 5.19.0 and by `zbus_names` 4.3.5.

**Advisory details:**

RustSec title: `` `zvariant` is unmaintained ``. Advisory date: 2026-10-16. The crate is no longer maintained as a standalone package. It was merged into `zbus` 6.0.0 as the `wire` module. Users who only need the D-Bus wire format are told to depend on `zbus` with default features disabled. Users of the GVariant format are told to move to `zgvariant`. The patched version list is empty. Cargo audit reports `No fixed upgrade is available!`

**Potential impact on Lumen:**

This is an upstream maintenance advisory, not a demonstrated vulnerability in Lumen. `zvariant` is the D-Bus value codec used by `zbus` 5, so it is part of the portal client linked into Lumen. The advisory does not name a parsing bug, a crash, or an affected function. The session bus is the peer: a portal process, or another connection on that bus, supplies the messages. Whether a future defect in this codec would be reachable that way is not established by this advisory. The concrete consequence today is that this crate version will not receive further standalone fixes.

**Severity:**

Informational (unmaintained). No CVSS score is published on the advisory.

**Current status:**

OPEN. No patched crate version exists, and the installed version is unchanged.

**Recommended remediation:**

The same `zbus` 6 migration as RUSTSEC-2026-0371. Lumen does not use the GVariant format itself, so `zgvariant` is not the migration path for this application. The parent that must change is `ashpd` / `zbus`, not a direct Lumen dependency line for `zvariant`.

**Additional considerations:**

`zvariant` 5.15.1 depends on `zvariant_derive` 5.15.1. The three unmaintained advisories leave the tree together.

**References:**

- https://rustsec.org/advisories/RUSTSEC-2026-0370
- https://github.com/z-galaxy/zbus/issues/2043
- Local advisory file: `~/.cargo/advisory-db/crates/zvariant/RUSTSEC-2026-0370.md`

### RUSTSEC-2026-0372 - zvariant_derive

**Classification:**

Unmaintained dependency. The RustSec advisory sets `informational = "unmaintained"`. It is not a vulnerability advisory.

**Affected dependency:**

- Crate: `zvariant_derive`
- Installed version: 5.15.1
- Direct or transitive: transitive (proc-macro)
- Dependency chain: `lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0 → `zvariant` 5.15.1 → `zvariant_derive` 5.15.1

**Advisory details:**

RustSec title: `` `zvariant_derive` is unmaintained ``. Advisory date: 2026-10-16. The derive macros moved into `zbus` 6.0.0. The patched version list is empty. Cargo audit reports `No fixed upgrade is available!`

**Potential impact on Lumen:**

This crate runs at compile time as a proc-macro for `zvariant`. It is not a runtime parser by itself. The advisory describes the end of standalone maintenance, not a macro soundness bug. It is still part of the build that produces the portal client inside Lumen.

**Severity:**

Informational (unmaintained). No CVSS score is published on the advisory.

**Current status:**

OPEN. No patched crate version exists, and the installed version is unchanged.

**Recommended remediation:**

The same `zbus` 6 migration as the two advisories above. Replacing only the derive crate is not possible while `zvariant` 5.15.1 depends on it.

**Additional considerations:**

Proc-macro crates are not linked into the shipped binary as runtime code. They still affect the code `zvariant` generates. This record does not treat that distinction as a reason to ignore the warning.

**References:**

- https://rustsec.org/advisories/RUSTSEC-2026-0372
- https://github.com/z-galaxy/zbus/issues/2043
- Local advisory file: `~/.cargo/advisory-db/crates/zvariant_derive/RUSTSEC-2026-0372.md`

### RUSTSEC-2026-0244 - gettext-rs

**Classification:**

Unsound code advisory. The RustSec advisory sets `informational = "unsound"` and categories `memory-corruption` and `thread-safety`. Cargo audit printed `Warning: unsound`. It is not classified as a vulnerability error, which matches the exit code of 0.

**Affected dependency:**

- Crate: `gettext-rs`
- Installed version: 0.7.7
- Direct or transitive: direct. `Cargo.toml` depends on `gettext-rs` 0.7 with the `gettext-system` feature.
- Dependency chain: `lumen` → `gettext-rs` 0.7.7

**Advisory details:**

RustSec title: `` `setlocale` and `TextDomain::init` are unsound as they access environment with no synchronization ``. Advisory date: 2026-08-06. Issued date on the RustSec page: 2026-08-09.

`gettext_rs::setlocale` and `gettext_rs::TextDomain::init` are safe functions in versions before 0.8.0. They can call the C locale and environment routines, which are not synchronized with Rust's environment lock. Calling them while another thread uses the environment can be a data race, which Rust treats as undefined behavior. The advisory says 0.8.0 fixes this by marking those two functions `unsafe` and documenting when they may be called. Cargo audit's solution line is `Upgrade to >=0.8.0 (patched)`.

The upstream issue (gettext-rs #64) discusses the gettext family as "MT-safe env", meaning the C library may call `getenv`. The published advisory's affected-function list is only `setlocale` and `TextDomain::init`, both for `< 0.8.0`. This record does not extend the finding to `gettext` itself.

**Potential impact on Lumen:**

Lumen calls the affected function. `src/main.rs` `init_locale` calls `setlocale(LocaleCategory::LcAll, "")` before `application::run`. A search of the Lumen sources found no use of `TextDomain::init`. Locale setup uses `bindtextdomain`, `bind_textdomain_codeset`, and `textdomain`, which are not in the advisory's affected-function list.

The call happens on the main thread. `init_schemas` may read or set `GSETTINGS_SCHEMA_DIR` on that same thread immediately before `init_locale`. GTK resource registration, the GTK application, and the Tokio runtime start after `init_locale` returns. No second thread of Lumen's own creation is running at the `setlocale` call. A data race would require some other thread in the process to touch the environment during that call. This review did not find one in Lumen's startup sequence. That is not a proof that no library constructor has started a thread, and it does not make the 0.7.7 function sound. The crate is compiled into the application and the named API is used.

This is an upstream unsound-API advisory that Lumen exercises, not a demonstrated crash or memory corruption in a running Lumen session.

**Severity:**

Informational (unsound), with RustSec categories memory-corruption and thread-safety. No CVSS score is published on the advisory.

**Current status:**

PATCH AVAILABLE. `gettext-rs` 0.8.0 is the patched release named by the advisory. Lumen still depends on 0.7 and the lockfile still resolves 0.7.7. A patched release existing is not remediation.

**Recommended remediation:**

In a separate change, raise the direct dependency to `gettext-rs` 0.8 (keeping `gettext-system` unless that feature flag changed) and update `init_locale` so the `setlocale` call matches the new `unsafe` API. Keep the call before any thread Lumen starts, and record that constraint next to the call. The safety documentation in 0.8.0 says these functions may be called only under the conditions the crate documents. Do not add an advisory ignore.

**Additional considerations:**

The 0.8.0 sources were not compiled in this documentation task. The expected source edit is the `setlocale` call. `gettext`, `bindtextdomain`, `bind_textdomain_codeset`, and `textdomain` are widely used in the UI and were not listed as affected functions. Confirm their signatures still match when the bump is actually made.

**References:**

- https://rustsec.org/advisories/RUSTSEC-2026-0244
- https://github.com/gettext-rs/gettext-rs/issues/64
- https://github.com/gettext-rs/gettext-rs/pull/156
- Local advisory file: `~/.cargo/advisory-db/crates/gettext-rs/RUSTSEC-2026-0244.md`

### Yanked crate - pin-project-lite

**Classification:**

Yanked package warning. Cargo audit printed `Warning: yanked` and did not print a RustSec id, title, date, URL, or solution. The local advisory database has no advisory whose package is `pin-project-lite`. This is not a RustSec vulnerability advisory.

**Affected dependency:**

- Crate: `pin-project-lite`
- Installed version: 0.2.17
- Direct or transitive: transitive
- Dependency chain: one lockfile version, 0.2.17, used by `async-broadcast` 0.7.2, `async-channel` 2.5.0, `event-listener` 5.4.2, `event-listener-strategy` 0.5.4, `futures-lite` 2.6.1, `futures-util` 0.3.34, `gio` 0.22.10, `ordered-stream` 0.2.0, `tokio` 1.54.1, and `tracing` 0.1.44. Each of those reaches `lumen` (directly, or through `yeelight`, `ashpd`, `zbus`, or the GTK crates). The macro output is compiled into those crates and therefore into Lumen.

**Advisory details:**

The scan only establishes that crates.io has yanked 0.2.17. It does not say why.

crates.io, checked while writing this record, lists 0.2.19 (published 2026-12-02) as the newest 0.2 release and as not yanked. 0.2.17 and 0.2.18 are yanked. The crates.io API returned no yank message.

The 0.2.19 changelog says releases may be yanked for a security bug, a soundness bug, or a regression, and it says 0.2.17 was yanked because of a bug fixed in 0.2.19. The 0.2.19 notes describe parser bugs: the macro accepted syntax that `pin-project` rejects. The first of those accepts `project_replace` and `PinnedDrop` on the same type, which can violate the pin drop guarantee. The others accept a handwritten `Drop` when `PinnedDrop` is disabled by `cfg`, a `PinnedDrop` impl for a different type, and unsupported trait names in `#[project(!Unpin)]`.

**Potential impact on Lumen:**

Lumen does not call `pin_project!` itself. The locked dependents do, so the macro that was yanked is part of the build.

A search of the source of those dependents, at the versions in `Cargo.lock`, found no file that contains both `project_replace` and `PinnedDrop`. Several files use one or the other, on different types. The drop-guarantee case described for 0.2.19 was not found in that search. The other rejected syntaxes were not each proven absent. This is not a demonstrated memory-safety bug in Lumen. It is a yanked transitive crate that the build still uses, with a published soundness fix that may or may not change the code those dependents generate.

**Severity:**

Cargo audit did not assign a severity. There is no RustSec score for this warning. The upstream changelog treats the yank as a bugfix release, including a pin drop-guarantee case.

**Current status:**

PATCH AVAILABLE. 0.2.19 is a non-yanked release that upstream says contains the fix. The lockfile still has 0.2.17. Cargo audit did not print an upgrade line for this warning. Presence of 0.2.19 is not remediation.

**Recommended remediation:**

In a separate change, refresh the lockfile so `pin-project-lite` resolves to 0.2.19. Prefer `cargo update -p pin-project-lite` once that release is selected, and then rebuild and re-run the test suite. Do not hand-edit `Cargo.lock` as part of documentation. If a parent crate's version requirement cannot accept 0.2.19, update that parent rather than forking the macro. After the update, run `cargo audit` again and keep both records.

**Additional considerations:**

0.2.19 was published the day before this scan. A lockfile written earlier could not have contained it. Compatibility risk is low for a 0.2.x macro crate, but the generated code of `tokio`, `futures-util`, and `zbus` is on the critical path and should be covered by the existing tests after the bump. This review did not compile 0.2.19.

**References:**

- Scan text: [cargo-audit-output.txt](cargo-audit-output.txt) (no URL was printed)
- https://crates.io/crates/pin-project-lite
- https://github.com/taiki-e/pin-project-lite/blob/v0.2.19/CHANGELOG.md
- https://github.com/taiki-e/pin-project-lite/issues/100

## 5. Remediation recommendations

Do these as a later code change. This record does not apply them.

1. **gettext-rs (RUSTSEC-2026-0244).** Bump the direct dependency to 0.8 or newer and adjust the `setlocale` call in `src/main.rs`. This is the only finding with both a patched release and a call to an affected function. Keep the call on the main thread before other threads start.

2. **pin-project-lite 0.2.17.** Move the lockfile to 0.2.19 and re-run tests. The scan's yank warning does not name a RustSec vulnerability. The upstream notes describe parser bugs, and the specific `project_replace` plus `PinnedDrop` combination was not found in the locked dependents. The crate should still stop being a yanked dependency.

3. **zbus_names, zvariant, and zvariant_derive.** There is no patched version of these crates. Plan an `ashpd` upgrade that brings `zbus` 6, which is where upstream moved the code. Until that exists, these three warnings stay open. Do not suppress them in cargo audit or `deny.toml` to make the scan look clean.

No finding in this scan calls for an emergency release by itself. The gettext upgrade is the one to schedule first because the affected API is called and the fix is already published.

## 6. Overall dependency security assessment

On 2026-12-03, `cargo audit` accepted the lockfile with five warnings and no vulnerability errors. The tree contains one direct unsound API that Lumen calls at startup, three unmaintained transitive crates behind the portal client, and one yanked macro crate used widely underneath Tokio, futures, tracing, and zbus.

Writing this record does not improve that posture. The installed versions are the ones in `Cargo.lock` at commit `4399e374c81ae24ee591466a2d254f9def43649e`.

## 7. Known limitations

- The terminal file that held the scan was no longer on disk when this record was written. `cargo-audit-output.txt` is the scan text captured from that snapshot at the start of this task, including the five warnings and the summary line. Leading spaces on the four status lines follow that snapshot. No advisory text was added to the output file.
- The command output has no timestamp. The snapshot file's modification time was 20:47 UTC.
- `cargo audit` was not run again. A second run would be a different execution and could see a newer advisory database.
- Patched releases were not compiled, and no dependency was updated.
- The pin-project-lite conclusion about the drop-guarantee pattern is a source search of the locked dependents named above. It is not a proof that every macro expansion is identical to 0.2.19.
- No CVSS scores were available, so none are stated.
- There is no previous dependency-audit directory to diff against.

## 8. References

- [cargo-audit-output.txt](cargo-audit-output.txt)
- https://rustsec.org/advisories/RUSTSEC-2026-0371
- https://rustsec.org/advisories/RUSTSEC-2026-0370
- https://rustsec.org/advisories/RUSTSEC-2026-0372
- https://rustsec.org/advisories/RUSTSEC-2026-0244
- https://github.com/z-galaxy/zbus/issues/2043
- https://github.com/gettext-rs/gettext-rs/issues/64
- https://github.com/taiki-e/pin-project-lite/blob/v0.2.19/CHANGELOG.md
- Application assessment: [SECURITY_AUDIT.md](../../runs/lumen-2026-12-03/SECURITY_AUDIT.md)
- Remediation: [REMEDIATION_REPORT.md](../../runs/lumen-2026-12-03/REMEDIATION_REPORT.md)
- Independent verification: [SECURITY_REAUDIT.md](../../runs/lumen-2026-12-03/SECURITY_REAUDIT.md)
