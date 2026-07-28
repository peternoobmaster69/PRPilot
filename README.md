# PRPilot

PRPilot is a local-first Tauri desktop app that checks whether a Git branch is ready for a pull request.

It reads Git data locally, classifies changed files, reports deterministic risks with an explainable score, detects JavaScript/TypeScript test commands, runs only commands the user explicitly confirms, and creates an editable PR draft. GitHub and OpenAI integrations are optional.

## Implemented workflow

- Select and validate a local Git repository.
- Detect current/base branches, ahead/behind state, dirty state, origin, commits, and changed-file statistics.
- Browse every local and remote branch already available in the repository, with searchable branch metadata and a read-only commit timeline.
- Review persisted analysis history per repository or local branch and reopen any historical scan.
- Classify source, test, config, dependency, documentation, migration, and CI files.
- Expand any changed file to inspect its unified line-by-line diff with old/new line numbers and added/removed highlighting.
- Parse JavaScript, JSX, TypeScript, and TSX with Tree-sitter and report only declarations, routes, suites, and tests that overlap changed diff lines.
- Detect missing tests, authentication-sensitive changes, unsafe local-storage signals, undocumented environment/API changes, dependency changes, migrations, and CI changes.
- Display evidence, recommendations, and the complete readiness-score breakdown.
- Detect `npm`, `pnpm`, or `yarn` scripts from `package.json`.
- Confirm every command before execution, capture output/exit status/duration, and support cancellation.
- Persist repositories, analyses, files, findings, test runs, settings, and drafts in local SQLite.
- Persist code-aware changed-symbol evidence and include it in the dashboard, risk findings, local/AI PR drafts, and reviewer context.
- Generate and edit a local Markdown PR draft, copy it, or create a GitHub draft PR.
- With explicit confirmation, link a local repository to an accessible GitHub repository as `origin`, then perform a non-force upstream push using the GitHub token from OS secure storage.
- Store GitHub and AI-provider credentials in OS-backed secure storage rather than SQLite.
- Keep AI disabled by default. When enabled, preview the exact compact, redacted context before using an OpenAI-compatible or custom provider.
- Choose readiness-report, GitHub-standard, or compact PR templates; every generated draft includes an exhaustive changed-file inventory.
- Open a newly created draft PR in the default browser.
- Show progress while analyzing, running tests, saving/regenerating drafts, creating PRs, and downloading updates.
- Persist native and frontend errors to rotating local log files.
- Check for and install cryptographically signed updates from release builds.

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
- AI provider: optional; AI assistance remains off until explicitly enabled. PRPilot supports OpenAI Responses-compatible and Chat Completions-compatible URLs with bearer, `api-key`, `x-api-key`, custom-header, or unauthenticated access.

For the standard OpenAI API, use `https://api.openai.com/v1`, the Responses API format, and bearer authentication. For Azure AI or another compatible provider, enter its base or full request URL, choose the API format it exposes, and select the authentication header required by that provider. URLs ending in `/v1` automatically receive `/responses` or `/chat/completions`; other URLs are used exactly as entered.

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

`.github/workflows/ci.yml` verifies frontend and Rust code on Windows and macOS. `.github/workflows/release.yml` validates versions and publisher credentials, builds signed platform bundles for `v*` tags, and generates the signed updater feed. See `docs/RELEASING.md` for the required updater, Windows, and Apple signing configuration.
