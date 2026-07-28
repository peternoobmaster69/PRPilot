# PRPilot

PRPilot is a local-first Tauri desktop app that checks whether a Git branch is ready for a pull request.

It reads Git data locally, classifies changed files, reports deterministic risks with an explainable score, detects JavaScript/TypeScript test commands, runs only commands the user explicitly confirms, and creates an editable PR draft. GitHub and OpenAI integrations are optional.

## Implemented workflow

- Select and validate a local Git repository.
- Detect current/base branches, ahead/behind state, dirty state, origin, commits, and changed-file statistics.
- Browse every local and remote branch already available in the repository, with searchable branch metadata and a read-only commit timeline.
- Review persisted analysis history per repository or local branch and reopen any historical scan.
- Classify source, test, config, dependency, documentation, migration, and CI files.
- Parse JavaScript, JSX, TypeScript, and TSX with Tree-sitter and report only declarations, routes, suites, and tests that overlap changed diff lines.
- Detect missing tests, authentication-sensitive changes, unsafe local-storage signals, undocumented environment/API changes, dependency changes, migrations, and CI changes.
- Display evidence, recommendations, and the complete readiness-score breakdown.
- Detect `npm`, `pnpm`, or `yarn` scripts from `package.json`.
- Confirm every command before execution, capture output/exit status/duration, and support cancellation.
- Persist repositories, analyses, files, findings, test runs, settings, and drafts in local SQLite.
- Persist code-aware changed-symbol evidence and include it in the dashboard, risk findings, local/AI PR drafts, and reviewer context.
- Generate and edit a local Markdown PR draft, copy it, or create a GitHub draft PR.
- Validate that a branch already exists on origin; PRPilot never pushes code.
- Store GitHub/OpenAI credentials in OS-backed secure storage rather than SQLite.
- Keep AI disabled by default. When enabled, send compact structured facts and optionally selected redacted diff hunks through the OpenAI Responses API.

## Project structure

```text
apps/desktop/
  src/                 React + TypeScript UI
  src-tauri/src/       Rust Git, rules, tests, persistence, AI, and GitHub core
  src-tauri/           Tauri configuration
```

The old root-level static prototype and its unused image assets have been removed. The small `apps/desktop/index.html` file is Vite's required application entry point.

## Prerequisites

- Node.js 20 or newer
- Rust stable with Cargo
- Git
- Tauri v2 operating-system prerequisites:
  - Windows: Microsoft C++ Build Tools and WebView2
  - macOS: Xcode Command Line Tools

## Run locally

```powershell
npm install
npm run tauri:dev
```

Frontend-only development is available with `npm run dev`, but repository access requires the Tauri runtime.

## Verify

```powershell
npm run typecheck
npm run build
npm run tauri:build -- --debug
```

Rust unit tests:

```powershell
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml
cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings
```

## Credentials and privacy

Configure credentials in Settings after launching the app:

- GitHub: use a fine-grained personal access token with pull-request write access.
- OpenAI: optional; AI assistance remains off until explicitly enabled.

PRPilot excludes full source files, `.env` values, ignored/generated files, and common secret-like values from AI context. Diff hunks are opt-in. Local deterministic analysis works without either credential.

## Troubleshooting repository selection

If PRPilot says a folder is not a Git repository, the folder does not contain valid Git metadata. Select an existing cloned repository, or initialize a new one before selecting it:

```powershell
git init -b main
git add .
git commit -m "Initial commit"
```

PRPilot compares the current branch with `main` or `master`, so a newly initialized repository needs an initial commit and a separate feature branch before it has a meaningful branch diff.

## Release builds

`.github/workflows/ci.yml` verifies frontend and Rust code on Windows and macOS. `.github/workflows/release.yml` builds platform bundles for `v*` tags. Production distribution still requires the repository owner to configure Windows signing and Apple signing/notarization secrets.
