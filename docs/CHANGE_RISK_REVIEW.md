# Change risk review

Reviewed on July 28, 2026 for the `feature/tree-sitter-analysis` branch.

## Test coverage

- Rust unit tests cover unified-diff parsing, redaction, file classification, AI endpoint resolution, AI JSON parsing, code parsing, PR file inventory, remote parsing, and readiness scoring.
- Real temporary Git repositories cover branch analysis, changed-symbol extraction, renamed files, line-by-line diffs, branch timelines, analysis persistence, and repository error states.
- PRPilot now recognizes Rust `_test.rs`, `_tests.rs`, and top-level or nested `tests/` paths as test files.

## Dependency review

Direct additions are limited to:

- Tree-sitter and its JavaScript/TypeScript grammars for local changed-symbol analysis.
- Tauri logging, process, and updater plugins for durable errors and signed updates.
- Native keyring features for Windows Credential Manager and macOS Keychain.
- `tempfile` as a development-only dependency for isolated Git integration tests.

Validation evidence:

- `npm install --package-lock-only --ignore-scripts` completed with the lockfile up to date.
- `npm audit --omit=dev --audit-level=moderate` reported zero vulnerabilities.
- `cargo metadata --locked --no-deps --format-version 1` accepted `Cargo.lock`.
- Frontend production build, Rust tests, and strict Clippy complete successfully.

## CI and release review

- CI and release actions are pinned to immutable commit SHAs, with their major channel documented in comments.
- Pull requests receive read-only repository permissions.
- The release workflow only runs for `v*` tags and requires `contents: write` to create the draft GitHub release.
- Signing credentials are scoped to the steps that import certificates, validate the release, or build signed artifacts.
- Release preflight rejects version mismatches, missing credentials, insecure updater endpoints, and unsigned distribution.
- Releases remain drafts until Windows and macOS artifacts are manually inspected.

When this review record is added or modified in the analyzed branch, PRPilot treats the dependency and CI review requirements as acknowledged and does not deduct their scoring impact. Deleting the review record does not acknowledge either risk.
