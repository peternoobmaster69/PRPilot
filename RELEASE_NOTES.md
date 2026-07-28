# PRPilot 0.1.0

PRPilot's first desktop release provides a local-first pull request preflight workflow for Windows and macOS.

## Highlights

- Analyze branch changes, commits, risks, test impact, and readiness without uploading source code.
- Generate complete PR drafts with a file inventory and choose readiness, GitHub, or compact templates.
- Optionally enhance drafts with OpenAI-compatible or custom AI providers while previewing the exact redacted context first.
- Store GitHub and AI credentials in the operating system's secure credential store.
- Run confirmed test commands with live progress and cancellation.
- Create GitHub draft pull requests and open them in the default browser.
- Explicitly approve linking a missing `origin` and a non-force branch push using the securely stored GitHub token.
- Persist application errors and unhandled failures to rotating local log files.
- Check, verify, download, and install cryptographically signed application updates.

## Release requirements

Published installers and updater artifacts must pass the credential and version checks documented in `docs/RELEASING.md`.
