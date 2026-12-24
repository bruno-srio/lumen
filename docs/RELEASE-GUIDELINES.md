# Release guidelines

These guidelines define how a Lumen release is reviewed, classified, documented, and presented on GitHub. They are the reference for anyone preparing a release, including the local Lumen Release Manager skill.

## Purpose and scope

Lumen is a small GNOME application for controlling Yeelight lights on the local network. People who install it need to know what changed, whether an update affects how they already use the app, and how to install the new package. A one-sentence summary is not enough for that.

Structured release notes replace the earlier GitHub descriptions, which were a short paragraph plus an install command. The new notes stay concise. They are not written at the length of a large server project.

Release notes are a summarized, user-facing account of a release. They do not replace the documentation, the source code, the tests, or Git history. Those remain the technical record. The notes explain the outcome of that record in ordinary language.

The audience is:

- People who use Lumen and want to know whether to update.
- People installing the Flatpak for the first time.
- Developers and packagers who need the version, the asset, and any compatibility change.

Release notes describe only the release being prepared. They do not describe uncommitted work, unmerged branches, or commits that land after the release commit.

## Release note principles

- Write in clear and accessible English.
- Keep descriptions concise but informative.
- Explain user-facing outcomes rather than internal implementation.
- Include useful technical terminology where it helps, such as Flatpak, LAN Control, or a sleep timer.
- Group related changes rather than listing individual commits.
- Avoid vague statements such as "various improvements" or "fixed several bugs".
- Never invent features, fixes, security improvements, or compatibility claims.
- Distinguish user-facing changes from internal maintenance.
- Do not exaggerate the importance of a change.
- Avoid unnecessary repetition.

A typical feature release should aim for approximately 200–500 words. A smaller maintenance release should be shorter. There is no artificial minimum or maximum.

Prefer a short labeled entry over a commit subject:

- **Device groups:** Each light shows its groups on one line. Groups that do not fit open from a chip.
- **Connection recovery:** A light that changes address is remembered only after it reports its power or brightness.

Do not write entries such as "Refactored connection handling", "Updated dependencies", or "Added more tests" unless that work changes something a user or packager needs to know.

## Release note categories

Include a category only when the release has something that belongs in it. Do not leave empty headings.

### 1. Overview

Always present. Two or three sentences describing the release's purpose and most significant changes. Do not list every change here.

### 2. New Features

Newly introduced user-facing functionality. Say what a person can now do.

### 3. Improvements

Enhancements to existing functionality, usability, performance, or accessibility. Say what became easier, clearer, or more reliable.

### 4. Bug Fixes

Corrections to previously broken or incorrect behavior. Name the problem and the effect on the person using the app.

### 5. Security

Relevant security fixes, mitigations, and meaningful improvements. Be precise. A mitigation is not the same as a complete fix. Do not add a Security section merely because a release touches network code. Do not include details that would make an attack easier.

Lumen talks only to lights on the local network. It has no Yeelight account, cloud API, or telemetry. Those facts belong in the documentation. Repeat them in release notes only when the release changes them or when a notice is required for the update.

### 6. Breaking Changes

Changes affecting compatibility, existing configurations, or established workflows. Explain what changed, who is affected, and what action is required. Use a GitHub warning block. Omit this section when there is no breaking change.

```markdown
> [!WARNING]
> Describe what changed, who is affected, and what action is required.
```

### 7. Important Notices

Information a person should know before updating, when it is not already a breaking change. Examples are a configuration migration, a changed permission, an installation requirement, deprecated behavior, or a known compatibility limit.

LAN Control must be enabled in the Yeelight mobile app before a light will answer Lumen. Mention that in a release only when the release changes discovery, first-run setup, or installation expectations. The standing instructions stay in [LAN-CONTROL.md](LAN-CONTROL.md).

### 8. Internal Changes

Refactoring, test infrastructure, CI, dependency updates, and build-system changes. Leave these out of the public notes unless they materially affect users, people packaging the app, or future maintenance.

### 9. Installation

Always present on the GitHub release. Name the actual asset and the install command verified for that release. Do not invent a package name, download URL, or command.

## GitHub release format

Use this Markdown structure. Omit any section that has no relevant changes, except Overview and Installation.

```markdown
# Lumen X.Y.Z

A short introduction describing the purpose and most important changes in this release.

## New Features

- **Feature name:** Explain what was introduced and what users can now do.

## Improvements

- **Area:** Explain what was improved and how it benefits users.

## Bug Fixes

- **Area:** Describe the problem that was fixed and its impact.

## Security

- Describe relevant security improvements, fixes, or mitigations.

## Breaking Changes

> [!WARNING]
> Describe what changed, who is affected, and what action is required.

## Important Notices

- Include important compatibility, configuration, migration, or upgrade information.

## Installation

Download `lumen-X.Y.Z.flatpak` from this release and install it with:

    flatpak install --user lumen-X.Y.Z.flatpak

The bundle needs the GNOME 51 runtime. It points at Flathub for that runtime. Lumen itself is not on Flathub.
```

Replace `X.Y.Z` with the version being released. Confirm the asset name against the bundle that was actually built. The current published pattern is `lumen-<version>.flatpak`, installed with `flatpak install --user lumen-<version>.flatpak`.

The GitHub release title is `Lumen X.Y.Z`. The tag is `vX.Y.Z`.

AppStream release notes in `data/io.github.bruno_srio.Lumen.metainfo.xml.in` stay a short paragraph for software centers. That paragraph must agree with the GitHub notes. It does not need to repeat every section.

Do not rewrite the descriptions of releases that are already published.

## What to inspect before writing

Use the repository, not a previous summary, as the source of truth.

1. Identify the current branch and run `git status --short --branch`.
2. Identify the latest published GitHub release and its tag.
3. Read the version in `Cargo.toml`, the `lumen` package in `Cargo.lock`, `meson.build`, and the newest `<release>` in the AppStream metainfo.
4. List the commits between the previous release tag and the commit being released.
5. Read the diffs, tests, and documentation for those commits.
6. Separate committed changes from anything still uncommitted. Uncommitted work is not part of the release.

If the branch, the version files, or the release range is unclear, stop and ask before drafting notes.

Classify each relevant change as a new feature, an improvement, a bug fix, a security change, a breaking change, an important notice, or an internal change. Group related commits into one entry.

## Versioning

Lumen uses `MAJOR.MINOR.PATCH`.

Every release preparation recommends the next version from the changes since the previous published release. Do not ask the maintainer to choose PATCH, MINOR, or MAJOR before that evaluation. The maintainer has final authority over the version. Do not assume the current version from an earlier conversation. Read the latest published tag and the version files.

When more than one bump could apply, use the highest applicable bump: MAJOR, then MINOR, then PATCH. Do not decide from the number of commits, changed files, or bug fixes. Evaluate the actual impact of the changes.

### PATCH

Increment PATCH when the release primarily contains bug fixes and maintenance:

- Bug fixes.
- Small corrections.
- Minor UI refinements.
- Backward-compatible maintenance.
- Dependency updates without significant functionality or compatibility changes.
- Internal improvements that do not introduce meaningful new functionality.

Example: `0.4.4` → `0.4.5`.

Several releases that contain only bug fixes continue to increment PATCH.

### MINOR

Increment MINOR when the release introduces meaningful new functionality or substantial backward-compatible improvements:

- New user-facing features.
- New device controls.
- New timer functionality.
- New keyboard shortcuts.
- Significant improvements to device management.
- New configuration capabilities.
- Substantial UX improvements that meaningfully expand existing functionality.

Example: `0.4.4` → `0.5.0`. Reset PATCH to zero.

A release that contains several bug fixes alongside meaningful new features normally receives a MINOR bump. New functionality still requires MINOR when the same release also contains bug fixes.

### MAJOR

Increment MAJOR for a deliberate major compatibility milestone or a substantial change that warrants a new major release:

- Major architectural or application transitions.
- Incompatible changes to established configuration formats.
- Removal of important existing functionality.
- Significant changes to supported interfaces or compatibility expectations.

Example: `0.9.0` → `1.0.0`. Reset MINOR and PATCH to zero.

### Pre-1.0.0

Lumen is currently pre-1.0.0. Follow Semantic Versioning's pre-1.0.0 rules: a MINOR release may introduce breaking changes. Do not automatically recommend MAJOR solely because a breaking change exists before 1.0.0.

Identify and document every breaking change. Evaluate its significance and explain whether a major milestone is justified.

### Other cases

- Changes that are purely internal do not automatically trigger MINOR.
- Evaluate dependency updates by their actual compatibility and user-facing impact.
- Security fixes are generally PATCH unless the release also contains meaningful new functionality or a major compatibility transition.
- Breaking changes must always be identified in the release notes.
- Unmerged and uncommitted changes do not influence the version recommendation for a release that targets the current committed `HEAD`.

If the bump is ambiguous, recommend the most appropriate version and explain the uncertainty. Do not silently choose a number.

The recommendation states the current version, the recommended version, the bump type, and the reason. When a lower bump would be insufficient, say why.

A release version must match in:

- `Cargo.toml`
- the `lumen` package in `Cargo.lock`
- `meson.build`
- the newest AppStream release in `data/io.github.bruno_srio.Lumen.metainfo.xml.in`

The Git tag is `v` followed by that version, and it must point at the release commit. `./scripts/lumen release` refuses a dirty tree, mismatched Cargo, Meson, and AppStream versions, or a tag that is not `HEAD`.

Do not change version files, tags, or release assets while only drafting notes. Those edits need explicit authorization.

## Packaging and assets

The public package is the Flatpak bundle produced by `./scripts/lumen release`. The command tests the tree and writes `$LUMEN_WORK/packages/v<version>/lumen-<version>.flatpak`. It does not tag, push, or publish. See [PACKAGING.md](PACKAGING.md).

The GitHub release asset is that bundle. Earlier releases attached only the `.flatpak` file.

AppStream screenshot URLs point at the release tag:

```text
https://raw.githubusercontent.com/bruno-srio/lumen/v<version>/data/screenshots/flathub/<file>.png
```

Those URLs work only after the tag is pushed. After the tag is public, open each URL and confirm that it loads.

When `Cargo.lock` changes, regenerate `build-aux/cargo-sources.json` with the Flatpak dependency workflow in [PACKAGING.md](PACKAGING.md). Do not modify the Flathub submission manifest. That manifest is maintained separately. The local manifests in `build-aux/` are not the Flathub submission.

## Checks

Use the project's existing commands. Do not claim a check passed unless it was run and the result was inspected.

Relevant checks include:

- `./scripts/lumen fmt`
- `./scripts/lumen check`
- `./scripts/lumen test`
- CI on the release commit: protocol tests, app tests, dependency audit, and the development Flatpak build
- `./scripts/lumen release --check` before building the release bundle
- `./scripts/lumen release` when a release bundle is being prepared

Report checks that passed, checks that failed, checks that were not run, and checks that could not run in the current environment. Do not fix unrelated warnings or refactor code as part of writing release notes.

Real-bulb checks need LAN Control and the same local network. Do not claim those checks passed unless they were run.

## Review before publication

Before presenting notes as ready, verify that:

- Every described feature exists in the code at the release commit.
- Every described fix addresses a real problem.
- Security claims match the implementation.
- Breaking changes are identified, and the required action is stated.
- Documentation changes that affect users are reflected.
- Unmerged or uncommitted work is not described as released.
- Internal work is not presented as a user-facing feature.
- Version numbers agree.
- The installation instructions match the asset that will be published.
- User configuration is not described as preserved or migrated without evidence.

Present the version recommendation first: the current version, the recommended version, the bump type, and the reasoning. Then present the previous release, the branch, the commit range, the classified changes, the complete GitHub notes, the version and packaging review, the checks that were actually run, and anything still unresolved.

## Publication

Drafting release notes does not authorize a release. Do not commit, tag, push, create a GitHub release, upload an asset, or announce a release unless that action was explicitly requested.

If publication is requested, confirm the version, the target commit, the release notes, and the assets before publishing. Do not publish as a side effect of preparing notes.

## Changelog

The repository has no changelog file. GitHub releases and the AppStream release list are the public history. A changelog may be added later. Do not create one as part of preparing a single release unless that work is requested separately.
