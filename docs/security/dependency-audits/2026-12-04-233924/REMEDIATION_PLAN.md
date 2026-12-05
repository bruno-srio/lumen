# Dependency remediation plan

This plan follows the `cargo audit` run recorded in [CARGO_AUDIT.md](CARGO_AUDIT.md) on 2026-12-04 23:39 UTC. It does not apply any change. `Cargo.toml`, `Cargo.lock`, and the application sources are unchanged.

The five warnings are identified and investigated. Fixes are planned. None is remediated.

## 1. Executive summary

Cargo audit exited 0 with five warnings and no vulnerability advisories. Two warnings have a published fix. The gettext fix needs a manifest edit before the resolver can see it. The pin-project-lite fix is a lockfile refresh the resolver already accepts. The other three warnings have no patched crate version and clear only when the portal stack moves to `zbus` 6.

| Order | Finding | Priority | Preferred fix | Manifest edit |
| --- | --- | --- | --- | --- |
| 1 | RUSTSEC-2026-0244, `gettext-rs` 0.7.7 | P2 | Depend on `gettext-rs` 0.9 and mark the existing `setlocale` call `unsafe` | Yes. `^0.7` rejects 0.8.0 and 0.9.0 |
| 2 | Yanked `pin-project-lite` 0.2.17 | P2 | `cargo update -p pin-project-lite`, which a dry run resolves to 0.2.19 | No |
| 3 | RUSTSEC-2026-0371, RUSTSEC-2026-0370, RUSTSEC-2026-0372 | P3 | One upgrade of `ashpd` from 0.13 to 0.14, which brings `zbus` 6 | Yes. Also raise the stated Rust minimum to 1.89 |

Do these as separate changes. Do not suppress any of the five in cargo audit or `deny.toml` to make the scan look clean. There is no `deny.toml` today, and this plan does not add one.

No finding here is a reason for an emergency release by itself. The gettext change is first because Lumen calls the function the advisory names, and the lockfile cannot move until the manifest does. The pin-project-lite change is next because it is a lockfile refresh the resolver already accepts. The zbus warnings stay open until the `ashpd` 0.14 migration, which is a larger compatibility change.

## 2. Findings and priorities

### RUSTSEC-2026-0244 — gettext-rs

**Priority:** P2

**Advisory classification:** Unsound (informational). RustSec categories: memory-corruption, thread-safety. Cargo audit did not print a CVSS score.

**Affected dependency:**

- Installed version: 0.7.7
- Direct dependency of `lumen`
- Chain: `lumen` 0.4.1 → `gettext-rs` 0.7.7
- Requirement: `gettext-rs` version `0.7`, feature `gettext-system`, in the root `Cargo.toml`

**Security assessment:**

`setlocale` and `TextDomain::init` are safe wrappers, before 0.8.0, around C locale and environment routines that are not synchronized with Rust's environment lock. Lumen calls `setlocale(LocaleCategory::LcAll, "")` from `init_locale` in `src/main.rs`. It does not call `TextDomain::init`. The call is on the main thread, after a possible `GSETTINGS_SCHEMA_DIR` update on that same thread, and before tracing, GTK, and the portal Tokio runtime. No Lumen thread is running yet. That order makes a race with Lumen's own threads unlikely. It does not make the 0.7.7 function sound, and it does not prove that a library constructor has not started a thread.

**Recommended solution:**

Raise the direct dependency to `gettext-rs` 0.9, keep `gettext-system`, and update `init_locale` so the `setlocale` call is an `unsafe` block. The block should state why this call meets the crate's safety text: it runs on the main thread before Lumen starts GTK, the portal runtime, or other threads of its own. Keep the call where it is, before `init_tracing`, `init_resources`, and `application::run`.

0.9.0 is the current crates.io release and is inside the advisory range `>= 0.8.0`. The 0.9.0 sources still export `gettext`, `bindtextdomain`, `bind_textdomain_codeset`, `textdomain`, and `LocaleCategory::LcAll` with the same safe signatures Lumen uses. `setlocale` and `TextDomain::init` are `unsafe`. The `gettext-system` feature still selects `gettext-sys/gettext-system`.

**Alternative solutions:**

- Depend on 0.8.0 instead. That is the minimum version the advisory names. It makes the same two functions `unsafe` and does not change `LocaleCategory` discriminants. 0.9.0 is preferred because it is the current release and the extra change is the locale-constant mapping, which on this glibc still uses 6 for `LC_ALL`, the same integer as `LcAll` in 0.7.7.
- Leave 0.7.7 in place and rely on the startup order. That leaves the unsound safe API in the build. This plan does not recommend that, and it does not recommend an advisory ignore.

**Expected changes:**

- Root `Cargo.toml` dependency line for `gettext-rs`
- `Cargo.lock` entries for `gettext-rs` and, if the resolver moves it, `gettext-sys`
- `src/main.rs`, the `setlocale` call
- No change expected in the other `gettext` call sites if the 0.9.0 signatures hold when compiled

**Suggested commands:**

`cargo update -p gettext-rs` does not leave 0.7.7. A dry run locked 0 packages. `cargo update -p gettext-rs --precise 0.9.0` fails while the requirement is `^0.7`: the dry run reported `failed to select a version for the requirement gettext-rs = "^0.7"` and candidate 0.9.0. The lockfile was not modified.

After the manifest says `0.9`:

```sh
cargo update -p gettext-rs
cargo tree -i gettext-rs
```

Run those inside the `yeelight-dev` Toolbox, the same way `./scripts/lumen` runs Cargo on this machine.

**Compatibility considerations:**

0.9.0 adds a direct `libc` dependency and maps `LocaleCategory` to platform constants. `libc` 0.2.191 is already locked. Lumen only uses `LcAll`. On this machine glibc defines `__LC_ALL` as 6, which is the 0.7.7 discriminant, so the integer passed for that variant does not change here. 0.9.0 declares no `rust-version`. The crate edition remains 2015. The UI call sites use `gettext`, which stays a safe function in the 0.9.0 sources. Confirm that at compile time rather than assuming a later 0.9 patch release keeps it.

The safety comment has to match the 0.9.0 docs: call `setlocale` before other threads and before POSIX signal handlers. GTK installation happens later in `application::run`. This plan does not claim that comment is a formal proof.

**Validation requirements:**

- `./scripts/lumen check`
- `./scripts/lumen test`
- `cargo audit`, expecting RUSTSEC-2026-0244 to be absent and the other warnings to be unchanged if this change lands alone
- Start the app far enough to pass `init_locale` and show a translated string. `po/pt_BR.po` is the translation catalog in the tree.

**Residual risks:**

The `unsafe` call is still a call to `setlocale`. A thread started before `main`, or a signal handler installed earlier, would sit outside the condition the crate documents. `gettext` itself is not listed as fixed by this advisory. Upgrading does not audit the rest of the gettext stack.

### Yanked crate — pin-project-lite

**Priority:** P2

**Advisory classification:** Yanked package warning. Cargo audit printed no RustSec id and no severity.

**Affected dependency:**

- Installed version: 0.2.17
- Transitive
- One lockfile copy, used by `async-broadcast` 0.7.2, `async-channel` 2.5.0, `event-listener` 5.4.2, `event-listener-strategy` 0.5.4, `futures-lite` 2.6.1, `futures-util` 0.3.34, `gio` 0.22.10, `ordered-stream` 0.2.0, `tokio` 1.54.1, and `tracing` 0.1.44
- Those parents require `pin-project-lite` at 0.2.x floors from 0.2.0 through 0.2.13. 0.2.19 satisfies the strictest of them.

**Security assessment:**

crates.io has yanked 0.2.17. The 0.2.19 changelog says the yank is for parser bugs, including one that accepts `project_replace` and `PinnedDrop` together and can violate the pin drop guarantee. Lumen does not invoke the macro. The parents above do. A search of their locked sources found no file containing both `project_replace` and `PinnedDrop`. Several files use one or the other. That search does not prove every other rejected syntax is absent, and it does not prove the generated code is harmless. The crate should stop being a yanked dependency.

**Recommended solution:**

Refresh the lockfile so `pin-project-lite` resolves to 0.2.19. Do not hand-edit `Cargo.lock`. Do not fork the macro. If a later parent release stops accepting 0.2.19, update that parent rather than pinning the yanked crate.

**Alternative solutions:**

- Wait for each parent to publish a lockfile that already uses 0.2.19, and pick those parents up later. That leaves the yanked crate in Lumen's build until every parent moves. The direct `cargo update -p pin-project-lite` is enough, because every current parent requirement already allows 0.2.19.
- There is no RustSec ignore to add, and this plan would not add a yanked-crate allow even if one existed, because a fixed release is selectable.

**Expected changes:**

- `Cargo.lock`, the `pin-project-lite` package entry, from 0.2.17 to 0.2.19
- No `Cargo.toml` edit
- No application source edit, unless 0.2.19 rejects syntax in a parent and that parent then needs an upgrade

**Suggested commands:**

A dry run on 2026-12-04 printed `Updating pin-project-lite v0.2.17 -> v0.2.19` and `not updating lockfile due to dry run`. The lockfile checksum was unchanged.

When implementing:

```sh
cargo update -p pin-project-lite
cargo tree -i pin-project-lite
```

**Compatibility considerations:**

0.2.19 is a 0.2.x macro crate with `rust-version` 1.37. The resolver can select it without a manifest change. The compatibility risk is compile-time: 0.2.19 rejects syntax that 0.2.17 accepted. The drop-guarantee combination was not found in the locked parents. The other new rejections were not exhaustively searched. Tokio, futures, tracing, and `zbus` are on the build path, so a failed macro expansion will show up as a compile error rather than a silent behavior change. This review did not compile 0.2.19.

**Validation requirements:**

- `./scripts/lumen check`
- `./scripts/lumen test`
- `cargo audit`, expecting the yanked `pin-project-lite` 0.2.17 warning to be gone
- `cargo tree -i pin-project-lite` should show 0.2.19 only

**Residual risks:**

Clearing the yank warning means the build uses the macro upstream published as the fix. It does not by itself prove every expansion in Tokio or `zbus` changed, or that it needed to. If 0.2.19 fails to compile a parent, the fallback is to upgrade that parent, not to stay on 0.2.17.

### RUSTSEC-2026-0371 — zbus_names

### RUSTSEC-2026-0370 — zvariant

### RUSTSEC-2026-0372 — zvariant_derive

**Priority:** P3 for all three. One change should clear all three. Updating one crate alone cannot.

**Advisory classification:** Unmaintained (informational) for each. Cargo audit printed `No fixed upgrade is available!` for each. No CVSS score.

**Affected dependency:**

- `zbus_names` 4.3.5, transitive, through `zbus` 5.19.0 and `zbus_macros` 5.19.0
- `zvariant` 5.15.1, transitive, through `zbus` 5.19.0, `zbus_macros` 5.19.0, and `zbus_names` 4.3.5
- `zvariant_derive` 5.15.1, transitive proc-macro, through `zvariant` 5.15.1
- The chain to the application is `lumen` → `ashpd` 0.13.13 → `zbus` 5.19.0
- `ashpd` 0.13.13 requires `zbus` 5.13. Dry runs of `cargo update -p zbus`, `cargo update -p zbus_names`, `cargo update -p zvariant`, `cargo update -p zvariant_derive`, and `cargo update -p ashpd` each locked 0 packages.

**Security assessment:**

These advisories say the crates are no longer maintained as standalone packages and that the code lives in `zbus` 6. They do not describe a defect in 4.3.5 or 5.15.1. Lumen links them because `ashpd` talks to XDG portals on the session bus (`src/portals.rs`, background portal and global shortcuts). Future fixes, if any are needed, will not be published as newer 4.x or 5.x releases of these three crates. That is a maintenance exposure on a message codec, not a demonstrated vulnerability in Lumen.

**Recommended solution:**

Upgrade `ashpd` from 0.13 to 0.14 so the portal client uses `zbus` 6 and these three crates leave the tree. 0.14.3 is the current 0.14 release on crates.io. Its published manifest depends on `zbus` version `6.0.0`. Keep Lumen's feature list `tokio`, `gtk4`, `background`, and `global_shortcuts`. Those features still exist on 0.14.3. Keep `default-features = false` unless a build shows that 0.14's default feature set is required.

After that upgrade, `cargo tree -i zbus_names`, `cargo tree -i zvariant`, and `cargo tree -i zvariant_derive` should report no packages. `zbus` 6 exposes the old crates as modules (`names`, `wire`). Lumen does not import those crates by name today.

The 0.14.0 release notes list the `zbus` 6 port as a breaking change. The 0.14.3 sources still contain the methods `src/portals.rs` calls, including `Background` request builders, `GlobalShortcuts` session and bind methods, `WindowIdentifier::from_native`, and `Activated::shortcut_id`. `BindShortcutsOptions` and `CreateSessionOptions` still implement `Default`. `Activated`'s options map type changed from `OwnedValue` to `OwnedVariant`. Lumen does not read it. Treat that as a source comparison, then compile. Adjust `src/portals.rs` if the compiler reports a signature change this reading missed.

Raise Lumen's stated Rust minimum from 1.87 to 1.89 in the root `Cargo.toml` `rust-version` field, and update [DEVELOPMENT.md](../../../DEVELOPMENT.md), which currently says Rust 1.87 or newer. The published `ashpd` 0.14.3 manifest sets `rust-version` to 1.89. The 0.14.0 release notes say the MSRV was lowered to 1.87. The package metadata is what Cargo ships, and it says 1.89. crates.io also lists `zbus` 6.6.0 with `rust-version` 1.89. The requirement `6.0.0` allows 6.6.0. This plan did not generate the future lockfile, so the exact `zbus` 6 patch version is whatever the resolver selects when the manifest allows 0.14.

The current toolchain, rustc 1.99.1, can compile `rust-version` 1.89. A build that still claims 1.87 would be wrong once this dependency is adopted.

**Alternative solutions:**

- Stay on `ashpd` 0.13 and accept the three warnings until a later `ashpd` is chosen. That is an explicit residual, not a suppression. It is reasonable if the 1.89 MSRV change is not wanted yet. It does not clear the advisories.
- Replace `ashpd` with another portal client. Lumen's use is small, but a second client would still speak D-Bus and would need its own review. This plan does not recommend that while `ashpd` 0.14 exists and still offers the features Lumen enables.
- Depend on `zgvariant` or on `zbus` directly for the wire types. Lumen does not use those APIs. The parent that must change is `ashpd`.
- Bump `zbus_names`, `zvariant`, or `zvariant_derive` by themselves. There is no newer release and the advisories list no patched versions. A dry run confirmed the resolver will not move them.

**Expected changes:**

- Root `Cargo.toml`: `ashpd` version from 0.13 to 0.14, and `rust-version` from 1.87 to 1.89
- `Cargo.lock`: removal of `zbus` 5.19.0, `zbus_macros` 5.19.0, `zbus_names` 4.3.5, `zvariant` 5.15.1, and `zvariant_derive` 5.15.1, replaced by the `zbus` 6 line `ashpd` 0.14.3 pulls in
- `docs/DEVELOPMENT.md`: the Rust 1.87 sentence
- `src/portals.rs` only if compilation shows an API difference
- `crates/yeelight` and `crates/yeelight-sim` do not depend on `ashpd`. Their `rust-version` of 1.85 can stay unless the workspace is being aligned on purpose. The root package is the one that will fail on 1.87.

**Suggested commands:**

Do not run `cargo update -p ashpd` alone. A dry run locked 0 packages because the requirement is 0.13.

After the manifest allows 0.14:

```sh
cargo update -p ashpd
cargo tree -i zbus_names
cargo tree -i zvariant
cargo tree -i zvariant_derive
cargo tree -i zbus
```

The three `-i` checks for the old crates should fail to find a package. `cargo tree -i zbus` should show a 6.x version.

**Compatibility considerations:**

This is the breaking change of the three tasks. `ashpd` 0.14 uses Rust edition 2024 inside that crate. Lumen can stay on edition 2021. The MSRV change is the project-level constraint: 1.89, from the published `ashpd` 0.14.3 metadata and from `zbus` 6.6.0's crates.io `rust_version`. API risk is concentrated in `src/portals.rs`. The methods that file calls were still present in the 0.14.3 sources read for this plan. They were not compiled. `zbus` 6 renames the wire crate to the `wire` module. That rename is inside `ashpd` 0.14, which already builds against it. Lumen has no direct `zbus` dependency to rename.

**Validation requirements:**

- `./scripts/lumen check`
- `./scripts/lumen test`
- `cargo audit`, expecting RUSTSEC-2026-0371, RUSTSEC-2026-0370, and RUSTSEC-2026-0372 to be absent
- `cargo tree -i zbus` shows 6.x and the three old crates are gone
- With a session bus, exercise the background-portal request and the global-shortcut listener in `src/portals.rs`. Those are the call sites. A compile-only check does not show that the portal replies still deserialize.

**Residual risks:**

`zbus` 6 can have its own future advisories. Moving off unmaintained standalone crates removes these three warnings. It does not freeze the portal stack. If `ashpd` 0.14.3's resolver selects a `zbus` 6 version whose `rust-version` is higher than 1.89, the stated minimum has to follow that version. This plan did not produce that lockfile.

Leaving the three warnings in place is the residual if the MSRV change is deferred. The advisories still would not describe a current defect. They would still mean no further standalone fixes.

## 3. Recommended implementation order

1. **gettext-rs (RUSTSEC-2026-0244).** Manifest change to 0.9, `unsafe` on the existing `setlocale` call, then `cargo update -p gettext-rs`. This is the only finding that names a function Lumen calls. `cargo update` cannot do it alone.
2. **pin-project-lite.** `cargo update -p pin-project-lite`, then a full check and test. A dry run already selects 0.2.19. Do this on its own so a macro compile failure is not mixed with the gettext edit.
3. **zbus_names, zvariant, and zvariant_derive.** One `ashpd` 0.14 upgrade, with the Rust minimum raised to 1.89, after the two smaller changes are in. Re-run `cargo audit` after each change and keep each scan's output. This plan's scan stays as the record of the tree before any of the three.

Each step should be re-audited. A clean scan is evidence only for the lockfile that was scanned.

## 4. What this plan does not do

- It does not edit `Cargo.toml` or `Cargo.lock`.
- It does not add audit ignores or a `deny.toml`.
- It does not treat the startup order of `setlocale` as a substitute for the 0.8.0 unsound fix.
- It does not treat the absence of `project_replace` together with `PinnedDrop` as a reason to keep the yanked macro.
- It does not mark the 2026-12-03 findings remediated. The versions are the same.
