# Release guidelines

These guidelines define how a Lumen release is reviewed, classified, documented, and presented on GitHub. They are the reference for anyone preparing a release, including the local Lumen Release Manager skill.

## Purpose and scope

Lumen is a small GNOME application for controlling Yeelight lights on the local network. People who install it need to know what changed, whether an update affects how they already use the app, and how to install the new package. A one-sentence summary is not enough for that.

Structured release notes replace the earlier GitHub descriptions, which were a short paragraph plus an install command. The new notes stay concise. They are not written at the length of a large server project.

Release notes are a summarized, user-facing account of a release. They do not replace the documentation, the source code, the tests, or Git history. Those remain the technical record. The notes explain the outcome of that record in ordinary language. They should read as a carefully written product announcement.

The audience is:

- People who use Lumen and want to know whether to update.
- People installing the Flatpak for the first time.
- Developers and packagers who need the version, the asset, and any compatibility change.

Release notes describe only the release being prepared. They do not describe uncommitted work, unmerged branches, or commits that land after the release commit.

## Release note principles

Public GitHub notes should read like a carefully written product announcement. They explain what changed and why it matters, without overwhelming the reader with implementation detail.

- Write in clear, accessible English. Use conversational but professional sentences that a developer would write for users.
- Keep descriptions concise but informative.
- Explain outcomes rather than listing every button, key, or interaction. Include important examples naturally inside the broader improvement.
- Preserve meaningful detail. Each entry should still say what changed, where it applies, what a person can now do differently, or what problem was resolved.
- Include useful technical terminology where it helps, such as Flatpak, LAN Control, or a sleep timer.
- Group closely related changes under a broader, meaningful heading, rather than listing individual commits or turning every interaction into its own bullet. Do not combine unrelated changes merely to shorten the notes.
- Prioritise the user-facing outcome over the individual implementation details.
- Avoid giving every dialog, button, shortcut, or interaction its own release-note entry when they contribute to the same improvement.
- Prefer a small number of substantial entries over many narrowly scoped ones.
- Include individual details only when they help users understand a meaningful difference or limitation.
- Do not sacrifice important information merely to make the notes shorter.
- Avoid vague statements such as "Improved the user experience", "various improvements", "various interface enhancements", "general stability improvements", or "fixed several bugs".
- Never invent features, fixes, security improvements, or compatibility claims.
- Distinguish user-facing changes from internal maintenance.
- Do not exaggerate the importance of a change.
- Avoid unnecessary repetition.
- Do not omit a meaningful security change, breaking change, or compatibility notice to make the notes shorter.
- Do not claim that a problem is fully resolved unless the implementation supports that claim.

Prefer natural sentences over mechanical lists of operations. Avoid robotic or repetitive sentence structures, excessive semicolons, overly formal descriptions, and repeatedly starting entries with "Added", "Improved", "Implemented", or "Fixed". Do not become overly casual or use marketing language. Do not explain obvious behaviour.

A typical feature release should aim for approximately 200–500 words. A smaller maintenance release should be shorter. There is no artificial minimum or maximum.

For a typical release, aim for approximately 2–4 meaningful entries across the relevant categories, rather than a separate entry for every commit or small improvement. This is a guideline, not a hard limit. Larger releases may naturally require more entries. Each entry should represent a meaningful improvement, fix, or notice.

Prefer a short labeled entry that describes the broader improvement:

- **Device groups:** Each light shows its groups on one line. Groups that do not fit open from a chip.
- **Connection recovery:** A light that changes address is remembered only after it reports its power or brightness.
- **Keyboard navigation:** Lumen now supports more keyboard-driven workflows, including dialogs, sleep timers, colour palettes, and group icons. You can navigate between controls, activate selections, and manage saved colours without relying on a mouse.

Do not turn every interaction into a separate bullet:

- Enter or Space applies the focused colour swatch or group icon.
- Delete or Backspace removes a focused saved colour.
- Tab moves directly between swatches and icons.

Do not write entries such as "Refactored connection handling", "Updated dependencies", or "Added more tests" unless that work changes something a user or packager needs to know.

## Consolidation

Before drafting public notes, group the inspected changes by their broader user-facing purpose. Identify every user-facing change, then decide which changes deserve an independent entry and which should be absorbed into a broader one.

If several changes improve the same workflow, they normally appear together. Keyboard support for dialogs, sleep timers, colour palettes, saved colours, and group icons is one improvement: keyboard navigation. Focus visibility is a separate outcome, because it changes how clearly the current control can be seen. A sleep-timer status bug remains a bug fix, because it corrects a different problem.

Do not preserve every change as a separate bullet and only rewrite its wording. Remove repetitive explanations and implementation-level details that do not materially help users. Draft the notes with the smallest number of entries that still communicates the release accurately.

## Style reference

The following example shows the intended public style and grouping. It is a writing reference only. It is not a template to copy for later releases, and it is not evidence of a published release. Group later changes according to their actual purpose.

```markdown
# Lumen 0.4.5

This release makes Lumen easier to navigate and use without a mouse. Keyboard support has been improved across dialogs, colour selection and group management, alongside a fix for sleep timers on powered-off lights.

## Improvements

- **Keyboard navigation:** Lumen now supports more keyboard-driven workflows, including dialogs, sleep timers, colour palettes, and group icons. You can navigate between controls, activate selections, and manage saved colours without relying on a mouse.
- **Focus visibility:** Keyboard focus is now easier to identify throughout the interface, making it clearer which colour, group icon or slider you're interacting with.

## Bug Fixes

- **Sleep timer:** Setting a sleep timer on a powered-off light could make it appear as though the timer had been scheduled successfully. Lumen now restores the previous timer status and explains that the light needs to be turned on.
```

That example has three meaningful entries: keyboard navigation, focus visibility, and more reliable sleep-timer feedback. Include a specific key, control, or limitation only when it helps a reader understand a meaningful difference.

## Internal report and public notes

The release preparation report and the GitHub release description serve different audiences.

The internal report is for the maintainer. It may include the full change breakdown, commit range, branch status, implementation details, tests and verification, packaging information, unresolved issues, and versioning reasoning. Technical detail is appropriate there. Keep that report concise and well organized.

The public GitHub notes are for people who use or install Lumen. They should:

- Focus on user-facing changes.
- Use natural language.
- Consolidate related changes into a small number of meaningful entries.
- Avoid internal development details.
- Avoid listing tests, refactoring, or CI changes unless that work matters to users or packagers.
- Avoid implementation filenames and internal architecture references.
- Remain readable without requiring technical knowledge.

Never copy the internal change breakdown directly into the public release description.

AppStream notes in `data/io.github.bruno_srio.Lumen.metainfo.xml.in` stay a short paragraph for software centers. Write that paragraph in the same public style, and keep it in agreement with the GitHub notes.

## Release note categories

Include a category only when the release has something that belongs in it. Do not leave empty headings.

Do not create a separate subsection for every minor interaction.

### 1. Overview

Always present. A natural introduction of approximately two sentences describing the main changes. Do not list every change here.

### 2. New Features

Newly introduced user-facing functionality. Say what a person can now do. Group related capabilities where appropriate.

### 3. Improvements

Enhancements to existing functionality, usability, performance, or accessibility. Say what became easier, clearer, or more reliable. Consolidate related usability and interface changes into one entry when they address the same area.

### 4. Bug Fixes

Corrections to previously broken or incorrect behavior. Explain the actual problem and its resolution in language users understand, including the effect on the person using the app.

### 5. Security

Relevant security fixes, mitigations, and meaningful improvements. Be precise and accurate, without unnecessary implementation details. A mitigation is not the same as a complete fix. Do not add a Security section merely because a release touches network code. Do not include details that would make an attack easier. Do not omit a meaningful security change to keep the notes short.

Lumen talks only to lights on the local network. It has no Yeelight account, cloud API, or telemetry. Those facts belong in the documentation. Repeat them in release notes only when the release changes them or when a notice is required for the update.

### 6. Breaking Changes

Changes affecting compatibility, existing configurations, or established workflows. Clearly explain what changed, who is affected, the compatibility impact, and what action is required. Use a GitHub warning block. Omit this section when there is no breaking change. Do not omit a breaking change to keep the notes short.

```markdown
> [!WARNING]
> Describe what changed, who is affected, and what action is required.
```

### 7. Important Notices

Information a person genuinely needs to know before updating, when it is not already a breaking change. Examples are a configuration migration, a changed permission, an installation requirement, deprecated behavior, or a known compatibility limit. Include only notices that affect the update.

LAN Control must be enabled in the Yeelight mobile app before a light will answer Lumen. Mention that in a release only when the release changes discovery, first-run setup, or installation expectations. The standing instructions stay in [LAN-CONTROL.md](LAN-CONTROL.md).

### 8. Internal Changes

Refactoring, test infrastructure, CI, dependency updates, and build-system changes. Leave these out of the public notes unless they materially affect users, people packaging the app, or future maintenance.

### 9. Installation

Always present on the GitHub release. Keep the instructions concise and accurate. Name the actual asset and the install command verified for that release. Do not invent a package name, download URL, or command.

## GitHub release format

Use this Markdown structure. Write the body in the public style described above. Omit any section that has no relevant changes, except Overview and Installation. Do not add a subsection for every minor interaction.

```markdown
# Lumen X.Y.Z

A natural introduction of approximately two sentences describing the main changes in this release.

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

AppStream release notes stay a short paragraph for software centers, written in the same public style. That paragraph must agree with the GitHub notes. It does not need to repeat every section.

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

Classify each relevant change as a new feature, an improvement, a bug fix, a security change, a breaking change, an important notice, or an internal change. Group related commits into one entry. Before drafting the public notes, consolidate related user-facing changes by their broader purpose, as described in the consolidation section.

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

Make one clear, decisive recommendation from the inspected changes. Explain the deciding factors in a short paragraph. Do not present subjective uncertainty in place of a recommendation, and do not debate alternative versions at length.

Mention an alternative only when genuine ambiguity could materially change the version decision. When a lower bump would be insufficient, say why as part of that same reasoning.

The recommendation uses this structure:

```markdown
Recommended version: X.Y.Z (PATCH/MINOR/MAJOR)

Reasoning: A short paragraph explaining why the changes justify this version increment.
```

Replace `X.Y.Z` with the version calculated from the repository. The internal report may also state the current version beside that recommendation.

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
- Public notes follow the writing principles, consolidate related changes into meaningful entries, and are not a copy of the internal change breakdown.
- Version numbers agree.
- The installation instructions match the asset that will be published.
- User configuration is not described as preserved or migrated without evidence.
- Meaningful security changes, breaking changes, and compatibility notices are still present.

Present the version recommendation first, using the structure in the versioning section. Then present the internal report: the previous release, the branch, the commit range, the classified changes, the version and packaging review, the checks that were actually run, and anything still unresolved. Present the complete public GitHub notes separately, written to the public style in these guidelines.

## Publication

Drafting release notes does not authorize a release. Do not commit, tag, push, create a GitHub release, upload an asset, or announce a release unless that action was explicitly requested.

If publication is requested, confirm the version, the target commit, the release notes, and the assets before publishing. Do not publish as a side effect of preparing notes.

## Changelog

The repository has no changelog file. GitHub releases and the AppStream release list are the public history. A changelog may be added later. Do not create one as part of preparing a single release unless that work is requested separately.
