# PRPilot Implementation Plan

## 1. Product Summary

**PRPilot** is a local-first desktop productivity tool for software engineers. It analyzes a developer's local Git branch before a pull request is opened, then highlights risks, missing tests, suggested actions, and generates a clean PR draft.

Core promise:

> Catch PR problems before your reviewer does.

Core workflow:

```text
Select local repo
-> Analyze current branch
-> Detect changed files, risks, missing tests
-> Recommend fixes and test commands
-> Generate PR draft
-> Create or copy PR
```

The first version should not try to become a full IDE, Git client, or generic AI coding assistant. It should focus on one high-value workflow: **PR readiness before opening a pull request**.

---

## 2. Recommended Tech Stack

```text
Desktop app:     Tauri v2
Frontend:        React + Vite + TypeScript
UI:              Tailwind CSS + shadcn/ui or Radix UI
Native engine:   Rust
Local database:  SQLite
Git analysis:    Git CLI first, git2/libgit2 later
Code parsing:    Tree-sitter
AI layer:        OpenAI API with structured JSON outputs
Integrations:    GitHub first
Packaging:       Tauri bundler + GitHub Actions
```

### Why this stack

- **Tauri** keeps the app lightweight and cross-platform for Windows and macOS.
- **React + TypeScript** makes UI development fast and maintainable.
- **Rust** handles local filesystem, Git, test execution, and secure operations.
- **SQLite** is enough for local app state, analysis history, PR drafts, and test results.
- **Tree-sitter** enables code-aware analysis without relying only on brittle regexes.
- **Git CLI first** reduces implementation complexity for the MVP.
- **OpenAI structured JSON output** keeps AI responses predictable and UI-friendly.

---

## 3. MVP Scope

### Must-have MVP features

```text
1. Open local Git repository
2. Detect current branch and compare against main/master
3. Show changed files, commits, additions, deletions
4. Classify changed files by type
5. Detect obvious PR risks
6. Suggest test commands
7. Run selected test commands locally
8. Generate PR summary
9. Generate PR description
10. Create GitHub PR or copy PR body
```

### Explicitly out of scope for MVP

```text
No full IDE
No code editing
No multi-provider GitHub/GitLab/Bitbucket support
No team dashboard
No cloud sync
No enterprise policy engine
No plugin marketplace
No complex onboarding system
No automatic or force code pushing
```

---

## 4. Product Architecture

Use a **local-first architecture**. The app should work against local files and Git history before anything is pushed remotely.

```text
┌──────────────────────────────────────────────┐
│ React / TypeScript UI                         │
│ Overview | Risks | Tests | PR Draft | Settings│
└───────────────────────┬──────────────────────┘
                        │ Tauri invoke/events
┌───────────────────────▼──────────────────────┐
│ Rust Core Engine                              │
│ Repo Manager                                  │
│ Git Analyzer                                  │
│ Diff Analyzer                                 │
│ Code Parser                                   │
│ Rule Engine                                   │
│ Test Runner                                   │
│ PR Composer                                   │
│ GitHub Integration                            │
└───────────────────────┬──────────────────────┘
                        │
        ┌───────────────┼────────────────┐
        │               │                │
┌───────▼───────┐ ┌─────▼──────┐ ┌──────▼──────┐
│ Local Git Repo│ │ SQLite DB  │ │ AI Provider │
│ Files + Diff  │ │ App State  │ │ Structured  │
│               │ │ Scan Cache │ │ Analysis    │
└───────────────┘ └────────────┘ └─────────────┘
```

### Boundary rule

```text
React displays state.
Rust owns filesystem, Git, test execution, secrets, and integrations.
```

Do not put Git parsing, filesystem access, token handling, or process execution directly in the frontend.

---

## 5. Main User Journey

### Happy path

```text
1. User opens PRPilot.
2. User selects a local Git repository.
3. App detects current branch, base branch, and ahead/behind count.
4. User clicks Analyze Branch.
5. App computes diff against base branch.
6. App classifies changed files.
7. App runs deterministic risk rules.
8. App recommends test commands.
9. User runs selected tests.
10. App captures pass/fail output.
11. App generates PR summary, risks, reviewer notes, and rollback plan.
12. User edits the PR draft.
13. User copies PR body or creates GitHub PR.
```

### MVP success scenario

```text
Engineer selects a local TypeScript repo.
App detects feature/auth-refresh branch.
App compares it against main.
App shows 18 changed files.
App flags auth/security risk.
App detects missing tests.
App suggests pnpm test auth.
Engineer runs tests inside app.
App generates PR title and body.
Engineer edits draft.
Engineer creates or copies the PR.
```

---

## 6. Core Data Flow

Every branch analysis should follow the same pipeline:

```text
1. Resolve repo path
2. Detect Git status
3. Detect base branch
4. Compute branch diff
5. Classify changed files
6. Parse important files
7. Extract facts
8. Run deterministic rules
9. Run suggested test commands if user approves
10. Build compact AI context
11. Generate structured AI analysis
12. Persist scan result
13. Render dashboard
14. Generate PR draft
```

Important design principle:

> Do not send raw repository data blindly to AI. Extract deterministic facts locally first, then send a compact structured context.

Example compact context:

```json
{
  "repo": "customer-portal",
  "base_branch": "main",
  "current_branch": "feature/auth-refresh",
  "changed_files": [
    {
      "path": "src/routes/auth.routes.ts",
      "status": "modified",
      "additions": 21,
      "deletions": 3,
      "signals": ["api_route_changed", "auth_related"]
    },
    {
      "path": ".env.example",
      "status": "modified",
      "signals": ["environment_variable_changed"]
    }
  ],
  "detected_risks": [
    {
      "type": "security",
      "severity": "high",
      "message": "Refresh token appears to be stored in localStorage"
    }
  ],
  "test_results": [
    {
      "command": "pnpm test auth",
      "status": "failed"
    }
  ]
}
```

---

## 7. Frontend Implementation

### Screens

```text
Overview
Risks
Tests
PR Draft
Reviewer Notes
Settings
```

### UI layout

```text
Left sidebar
Top repo/branch bar
Main analysis area
Right contextual panel
Bottom status bar
```

### Recommended frontend libraries

```text
react
vite
typescript
zustand
@tanstack/react-query
react-hook-form
zod
tailwindcss
shadcn/ui or radix-ui
lucide-react
monaco-editor, optional later
```

### UI responsibilities

The frontend should:

- Display repository and branch state.
- Trigger Tauri commands.
- Render analysis results.
- Provide editable PR draft fields.
- Show risk and test status clearly.
- Allow users to copy or create a PR.
- Never directly handle filesystem or token-sensitive operations.

---

## 8. Rust Core Engine

The Rust backend should expose Tauri commands similar to:

```rust
select_repo(path) -> RepositoryInfo
get_repo_status(repo_id) -> GitStatus
analyze_branch(repo_id, options) -> AnalysisResult
get_analysis(scan_id) -> AnalysisResult
run_test_command(repo_id, command) -> TestRunResult
generate_pr_draft(scan_id) -> PullRequestDraft
create_github_pr(repo_id, draft_id) -> PullRequestResult
save_settings(settings) -> AppSettings
```

### Rust modules

```text
repo_manager.rs      Repository selection and validation
git_analyzer.rs      Git branch, status, diff, commit data
diff_analyzer.rs     Changed-file classification and hunk extraction
code_parser.rs       Tree-sitter parsing and symbol extraction
rule_engine.rs       Deterministic risk detection
test_runner.rs       Local command detection and execution
ai_analyzer.rs       AI context builder and structured response handling
pr_composer.rs       PR title/body generation and templating
github_client.rs     GitHub API integration
db.rs                SQLite persistence
security.rs          Secret storage, redaction, safe execution
```

---

## 9. Git Analyzer

For MVP, shell out to the Git CLI. It is easier and more reliable than starting with a Rust Git library.

Commands to wrap:

```bash
git rev-parse --show-toplevel
git branch --show-current
git status --porcelain=v1
git rev-list --left-right --count main...HEAD
git diff --name-status main...HEAD
git diff --numstat main...HEAD
git diff --unified=80 main...HEAD -- <file>
git log --oneline main..HEAD
git remote -v
```

### Git analyzer outputs

```ts
type GitStatus = {
  repoPath: string;
  repoName: string;
  currentBranch: string;
  baseBranch: string;
  ahead: number;
  behind: number;
  hasUncommittedChanges: boolean;
  remoteUrl?: string;
};
```

```ts
type ChangedFile = {
  path: string;
  status: "added" | "modified" | "deleted" | "renamed";
  additions: number;
  deletions: number;
  extension: string;
  category:
    | "source"
    | "test"
    | "config"
    | "dependency"
    | "documentation"
    | "migration"
    | "ci"
    | "unknown";
  riskSignals: string[];
};
```

---

## 10. Changed-file Classification

Use deterministic rules to classify files.

```text
package.json / pnpm-lock.yaml / yarn.lock       -> dependency
.env.example / config/*                         -> config
*.test.ts / *.spec.ts / __tests__/*             -> test
migrations/*                                    -> migration
.github/workflows/*                             -> ci
routes/* / controllers/* / openapi.yaml         -> api
auth/* / token/* / session/*                    -> auth/security
README.md / docs/*                              -> documentation
```

This classification drives the risk model, UI grouping, and AI context.

---

## 11. Code Parser

Use Tree-sitter for JavaScript and TypeScript first.

Extract:

```text
Changed functions
Exported symbols
Route definitions
Controller methods
Service methods
Imports
New dependencies
Test functions
```

### MVP language support

```text
TypeScript
JavaScript
TSX
JSON
YAML
Markdown
```

### Later language support

```text
Python
Go
Java
C#
```

Do not overbuild language support before the TypeScript/JavaScript workflow is excellent.

---

## 12. Rule Engine

The rule engine is the backbone of the product. AI should explain findings, but deterministic rules should detect them.

Example rules:

```yaml
- id: auth_token_localstorage
  severity: blocking
  category: security
  condition:
    file_contains_any:
      - "localStorage.setItem"
      - "localStorage.getItem"
    path_contains_any:
      - "auth"
      - "token"
      - "session"
  message: "Auth token appears to be stored in localStorage."
  recommendation: "Use httpOnly secure cookies or another safer token storage pattern."

- id: env_added_without_docs
  severity: medium
  category: config
  condition:
    changed_file: ".env.example"
    no_changed_file_contains_any:
      - "README"
      - "docs/"
  message: "Environment variable changed without documentation update."

- id: api_route_changed_without_openapi
  severity: medium
  category: api
  condition:
    path_contains_any:
      - "routes"
      - "controllers"
    no_changed_file_contains_any:
      - "openapi"
      - "swagger"
  message: "API route changed without API contract documentation update."

- id: source_changed_without_tests
  severity: high
  category: testing
  condition:
    source_files_changed: true
    test_files_changed: false
  message: "Source files changed but no test files changed."
```

### Initial rule categories

```text
Security
API change
Test coverage
Configuration
Dependency
Migration
CI/CD
Performance-sensitive change
Documentation gap
```

---

## 13. Test Command Detection and Runner

Detect likely commands from repository files:

```text
package.json scripts
pnpm-lock.yaml / yarn.lock / package-lock.json
pytest.ini / pyproject.toml
go.mod
pom.xml
build.gradle
*.sln / *.csproj
```

For the MVP, focus on JavaScript/TypeScript package scripts.

Example `package.json`:

```json
{
  "scripts": {
    "lint": "eslint .",
    "typecheck": "tsc --noEmit",
    "test": "vitest",
    "test:coverage": "vitest --coverage"
  }
}
```

Suggested commands:

```text
pnpm lint
pnpm typecheck
pnpm test
pnpm test auth
pnpm test --coverage
```

### Safety rule

Never silently execute arbitrary scripts. Show the command, explain what will run, and require user action.

### Test result shape

```ts
type TestRunResult = {
  command: string;
  status: "passed" | "failed" | "cancelled" | "timeout";
  exitCode?: number;
  durationMs: number;
  stdout: string;
  stderr: string;
};
```

---

## 14. AI Analyzer

Use AI for:

```text
1. Human-readable branch summary
2. Risk explanation
3. Reviewer notes
4. PR description generation
5. Rollback plan drafting
```

Do not use AI for:

```text
Credential handling
Git operations
Filesystem permissions
Test execution
Final security verdict without deterministic evidence
```

### Structured output schema

```json
{
  "verdict": "ready | not_ready | risky",
  "confidence_score": 0,
  "summary": "",
  "what_changed": [],
  "risks": [
    {
      "title": "",
      "severity": "blocking | high | medium | low",
      "category": "security | api | testing | config | dependency | migration | performance",
      "evidence": "",
      "recommendation": ""
    }
  ],
  "recommended_actions": [],
  "test_recommendations": [],
  "pr_draft": {
    "title": "",
    "summary": "",
    "changes": [],
    "risks": [],
    "test_evidence": [],
    "reviewer_notes": "",
    "rollback_plan": ""
  }
}
```

### AI design rule

The frontend should never parse free-form AI text. It should render structured JSON only.

---

## 15. SQLite Database Schema

Use SQLite for local app state, cached analyses, test history, and PR drafts.

```sql
CREATE TABLE repositories (
  id TEXT PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  provider TEXT,
  remote_url TEXT,
  default_branch TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE analysis_runs (
  id TEXT PRIMARY KEY,
  repository_id TEXT NOT NULL,
  branch_name TEXT NOT NULL,
  base_branch TEXT NOT NULL,
  status TEXT NOT NULL,
  risk_score INTEGER,
  test_score INTEGER,
  verdict TEXT,
  created_at TEXT NOT NULL,
  FOREIGN KEY (repository_id) REFERENCES repositories(id)
);

CREATE TABLE changed_files (
  id TEXT PRIMARY KEY,
  analysis_run_id TEXT NOT NULL,
  path TEXT NOT NULL,
  status TEXT NOT NULL,
  additions INTEGER NOT NULL,
  deletions INTEGER NOT NULL,
  category TEXT,
  risk_signals TEXT,
  FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id)
);

CREATE TABLE findings (
  id TEXT PRIMARY KEY,
  analysis_run_id TEXT NOT NULL,
  rule_id TEXT,
  title TEXT NOT NULL,
  category TEXT NOT NULL,
  severity TEXT NOT NULL,
  message TEXT NOT NULL,
  evidence TEXT,
  recommendation TEXT,
  file_path TEXT,
  line_number INTEGER,
  FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id)
);

CREATE TABLE test_runs (
  id TEXT PRIMARY KEY,
  analysis_run_id TEXT NOT NULL,
  command TEXT NOT NULL,
  status TEXT NOT NULL,
  exit_code INTEGER,
  duration_ms INTEGER,
  stdout TEXT,
  stderr TEXT,
  created_at TEXT NOT NULL,
  FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id)
);

CREATE TABLE pr_drafts (
  id TEXT PRIMARY KEY,
  analysis_run_id TEXT NOT NULL,
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  provider TEXT,
  external_pr_url TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id)
);

CREATE TABLE app_settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
```

### Secret storage

Do not store GitHub tokens or AI API keys in SQLite. Use secure OS-backed storage or Tauri Stronghold.

---

## 16. GitHub Integration

MVP GitHub features:

```text
Connect GitHub account
Detect remote repository
Create pull request
Set PR title
Set PR body
Mark as draft PR
Open PR URL
```

### Flow

```text
1. User connects GitHub.
2. Store token securely.
3. Read git remote origin URL.
4. Resolve owner/repo.
5. Check whether current branch exists remotely.
6. If `origin` is missing, ask for the GitHub repository and request permission to link it after verifying token access.
7. If the branch is not pushed, request explicit permission for a non-force upstream push.
8. Push only after approval, using the GitHub token from OS secure storage without persisting it in Git configuration.
9. Create PR with head/base/title/body.
10. Open PR URL in browser.
```

### Important MVP constraint

PRPilot must never link or push automatically and must never force-push. If `origin` is missing, verify the selected GitHub repository with the securely stored token and require explicit confirmation before changing local Git configuration. If the current branch is missing on origin, show the exact non-force push command and require a separate confirmation. Never persist the token in the remote URL or Git configuration.

---

## 17. Readiness Scoring Model

Keep scoring simple and explainable.

```text
Start at 100

Blocking security issue:       -30
High severity issue:           -20
Medium issue:                  -10
Low issue:                     -3
Test command failed:           -15
No test files changed:         -15
Dependency changed:            -10
Migration changed:             -15
Auth/security files changed:   -15
CI config changed:             -10
PR draft missing rollback:     -5
```

Verdicts:

```text
80-100: Ready
60-79:  Ready with notes
40-59:  Risky
0-39:   Not ready
Any blocking issue: Not ready
```

Show the scoring breakdown in the UI. Engineers will only trust the score if they can see exactly why it changed.

---

## 18. Privacy and Security Requirements

This app touches source code, so privacy must be a product feature from day one.

### Required rules

```text
Local-first by default
Never upload full repo
Never upload .env files
Never upload secrets
Respect .gitignore
Redact tokens, keys, passwords, connection strings
Show exactly what context will be sent to AI
Allow AI provider to be disabled
Allow copy-only mode with no GitHub integration
Store API keys and GitHub tokens in secure storage
```

### Safe AI context

Send:

```text
File paths
Diff summaries
Selected small hunks
Rule findings
Test command results
Function/class names
Package names
```

Do not send:

```text
Full source files
.env values
Private keys
Large generated files
node_modules
Build artifacts
Entire logs
Credentials
```

---

## 19. Packaging and Release

Use GitHub Actions for Windows and macOS builds.

### Pull request pipeline

```text
TypeScript lint
TypeScript test
Rust fmt
Rust clippy
Rust tests
Build frontend
Build Tauri app in debug mode
```

### Tagged release pipeline

```text
Build Windows installer
Build macOS app/DMG
Sign Windows artifact
Sign and notarize macOS artifact
Generate updater artifacts
Publish GitHub release
```

### Distribution note

For macOS distribution outside the App Store, plan for signing and notarization. For Windows, plan for code signing once the app is distributed beyond private/internal testing.

---

## 20. Implementation Milestones

### Current implementation status — July 28, 2026

| Milestone | Status | Evidence |
|---|---|---|
| 0. Product Skeleton | Complete | Native Tauri app, navigation, responsive dark UI, and local settings are implemented. |
| 1. Local Repo Detection | Complete | Real repository selection, validation, branch/base detection, ahead/behind, dirty state, and actionable errors are implemented. |
| 2. Diff Dashboard | Complete | Real changed-file statistics, categories, commits, branches, timelines, persisted analysis history, and on-demand line-by-line file diffs are implemented. |
| 3. Rule-based Risk Engine | Complete | Deterministic findings, evidence, recommendations, changed-symbol parsing, and explainable scoring are implemented. |
| 4. Test Detection and Runner | Complete | Package-script detection, explicit confirmation, live progress, cancellation, output, status, and persistence are implemented. |
| 5. AI-generated Analysis | Complete | AI is optional and supports configurable Responses/Chat Completions URLs and authentication; exact redacted context preview and secure key storage are implemented. |
| 6. PR Draft Screen | Complete | Editable/previewable drafts, local persistence, regeneration feedback, three templates, clipboard copy, and exhaustive changed-file inventory are implemented. |
| 7. GitHub Create PR | Complete | Permission-gated origin linking and non-force branch push, secure token use, draft PR creation, URL persistence, and automatic browser opening are implemented. |
| 8. Packaging | Implementation complete; publishing gated | Windows debug/release MSI and NSIS bundles build and launch locally. Signed updater, durable logs, release notes, and Windows/macOS release automation are configured. A real GitHub remote plus publisher-owned Windows, Apple, and updater signing credentials are still required to execute and validate public Windows/macOS distribution. |

Local verification completed on Windows: TypeScript typecheck/build, Rust formatting, strict Clippy, 28 Rust tests, debug installers, release installers, and executable launch smoke test all pass.

### Milestone 0: Product Skeleton

Deliverables:

```text
Tauri + React app boots on Windows/macOS
Dark UI shell
Sidebar
Top repo/branch bar
Dummy dashboard using mock data
Local settings page
```

Definition of done:

```text
App launches successfully.
User can navigate between Overview, Risks, Tests, PR Draft, and Settings.
UI looks close to the mockups.
```

---

### Milestone 1: Local Repo Detection

Deliverables:

```text
Repo picker
Validate selected folder is a Git repo
Show repo name
Show current branch
Show default/base branch
Show ahead/behind count
Show dirty working tree status
```

Definition of done:

```text
Selecting a repo populates the header with real Git data.
Invalid folders are handled gracefully.
No AI is involved yet.
```

---

### Milestone 2: Diff Dashboard

Deliverables:

```text
Changed file list
Additions/deletions
File classification
Commit list
Branch overview cards
Changed-files panel
Expandable unified diff with old/new line numbers
```

Definition of done:

```text
Overview screen works from real local Git diff.
Changed files are grouped into source/test/config/dependency/docs.
```

---

### Milestone 3: Rule-based Risk Engine

Deliverables:

```text
Security rules
API change rules
Config change rules
Dependency change rules
Missing test rules
Migration rules
Risk severity scoring
```

Definition of done:

```text
Risks screen shows deterministic findings without AI.
Each finding includes evidence, affected file, severity, and recommendation.
```

---

### Milestone 4: Test Command Detection and Runner

Deliverables:

```text
Detect package manager
Read package.json scripts
Recommend commands
Run selected commands
Capture exit code/stdout/stderr
Store test history
Show pass/fail chips
```

Definition of done:

```text
Tests screen can run pnpm/npm/yarn commands from the selected repo.
Failed commands are visible and linked to the analysis result.
```

---

### Milestone 5: AI-generated Analysis

Deliverables:

```text
Compact analysis context builder
Structured AI response schema
Branch summary
What changed
Risk explanation
Recommended actions
Reviewer notes
PR draft
```

Definition of done:

```text
AI output is valid structured JSON.
UI never depends on free-form text parsing.
User can regenerate PR draft.
User can edit generated PR draft.
```

---

### Milestone 6: PR Draft Screen

Deliverables:

```text
Editable PR title
Editable PR body
Template selector
Sections: Summary, Changes, Risks, Test Evidence, Reviewer Notes, Rollback Plan
Copy to clipboard
Markdown preview
```

Definition of done:

```text
User can produce a clean PR description from a local branch analysis.
```

---

### Milestone 7: GitHub Create PR

Deliverables:

```text
GitHub auth
Resolve origin remote
Validate base/head branch
Explicitly confirm linking a missing origin and pushing a missing remote branch without force
Create draft PR
Open PR in browser
Store PR URL
```

Definition of done:

```text
User can create a GitHub PR from the generated draft. If origin is missing, the user can explicitly link an accessible GitHub repository using the securely stored token. If the branch is missing remotely, the user can separately approve a non-force push.
```

---

### Milestone 8: Packaging

Deliverables:

```text
Windows installer
macOS DMG/app bundle
App icon
Auto-update config
Crash/error logging
Release notes
```

Definition of done:

```text
A non-developer can install the app on Windows and macOS.
```

---

## 21. Suggested Folder Structure

```text
prpilot/
  apps/
    desktop/
      src/
        app/
        components/
        features/
          overview/
          risks/
          tests/
          pr-draft/
          settings/
        lib/
        stores/
      src-tauri/
        src/
          commands/
          core/
            repo_manager.rs
            git_analyzer.rs
            diff_analyzer.rs
            code_parser.rs
            rule_engine.rs
            test_runner.rs
            ai_analyzer.rs
            pr_composer.rs
            github_client.rs
          db/
          security/
          types/
        tauri.conf.json
  packages/
    shared/
      schemas/
      types/
      rules/
```

---

## 22. Practical First Build Order

Build in this order:

```text
1. Static UI from mockups
2. Repo picker
3. Git status
4. Changed files
5. Rule engine
6. Risk dashboard
7. Test command detection
8. Test runner
9. AI summary
10. PR draft
11. GitHub create PR
12. Installer
```

This order matters. If AI is built first, the product risks becoming a flashy demo with weak foundations. If Git analysis, rules, and test execution are built first, the AI layer becomes genuinely useful.

---

## 23. Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---:|---|
| AI output is inconsistent | High | Use strict JSON schema and validate with Zod/Rust types |
| Users do not trust the readiness score | High | Show scoring breakdown and evidence for every finding |
| App accidentally sends sensitive code to AI | Critical | Redaction, preview-before-send, local-first default |
| Test command execution feels risky | High | Require explicit user approval before every command |
| Git edge cases become messy | Medium | Start with simple Git CLI support and clear error states |
| macOS signing/notarization delays release | Medium | Plan signing early, test release pipeline before launch |
| Product feels too generic | High | Stay focused on PR readiness, not broad AI coding |

---

## 24. Launch Criteria

The MVP is ready to release privately when:

```text
App installs on Windows and macOS.
User can select a real GitHub TypeScript repository.
App detects branch status and changed files.
App produces deterministic risk findings.
App suggests and runs test commands with user approval.
App generates a usable PR draft.
User can copy the PR body or create a GitHub PR.
Sensitive files and secrets are not sent to AI.
Core workflow completes without manual database or CLI setup.
```

---

## 25. Post-MVP Roadmap

### Version 1.1

```text
GitLab support
Better custom PR templates
Configurable risk rules
Repository-specific settings
Markdown preview improvements
```

### Version 1.2

```text
Python and Go support
OpenAPI/GraphQL contract diffing
Reviewer routing rules
Better test coverage parsing
Local-only AI provider support through Ollama
```

### Version 1.3

```text
Team policy packs
Enterprise GitHub support
Shared rule presets
Audit-friendly PR evidence bundle
Offline mode improvements
```

### Version 2.0

```text
Team dashboard
Cross-repo risk patterns
Organization-level PR quality analytics
Plugin system
Self-hosted enterprise edition
```

---

## 26. Final Recommendation

Build the MVP as:

```text
Tauri + React + TypeScript + Rust + SQLite + Git CLI + Tree-sitter + GitHub
```

Start with TypeScript/JavaScript repositories and GitHub only.

The strongest first version is not an AI coding assistant. It is a **PR preflight tool** that tells an engineer:

```text
What changed?
What is risky?
What tests should I run?
Am I ready to open this PR?
What should the PR description say?
``

That is a specific, painful, and valuable workflow.
