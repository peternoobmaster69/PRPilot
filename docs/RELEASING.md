# Releasing PRPilot

Releases are produced by `.github/workflows/release.yml` when a `v*` tag is pushed. The tag must exactly match the versions in `package.json` and `apps/desktop/src-tauri/tauri.conf.json`.

## One-time publisher setup

1. Add a Git remote and host the repository on GitHub. The updater feed defaults to:
   `https://github.com/<owner>/<repository>/releases/latest/download/latest.json`.
2. Generate a Tauri updater signing key pair with `npm run tauri signer generate`.
3. Store `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as GitHub Actions secrets.
4. Store the matching public key as the `TAURI_UPDATER_PUBKEY` GitHub Actions variable.
5. Add the macOS signing/notarization secrets used by the workflow.
6. Add a base64-encoded Windows code-signing PFX as `WINDOWS_CERTIFICATE` and its password as `WINDOWS_CERTIFICATE_PASSWORD`.

Do not commit private keys, certificates, passwords, or API tokens.

## Release checklist

1. Update the versions and `RELEASE_NOTES.md`.
2. Run `npm ci`, `npm run typecheck`, `npm run build`, `cargo test`, and `cargo clippy`.
3. Commit the release changes, create the matching `v<version>` tag, and push it.
4. Confirm both Windows and macOS jobs pass.
5. Inspect the draft GitHub release, its installers, signatures, and generated `latest.json`.
6. Install each artifact on a clean machine and verify analysis, settings, AI context preview, PR creation, logs, and update checking.
7. Publish the draft release only after both platform checks pass.

The workflow intentionally fails when publisher credentials are absent. This prevents an unsigned installer or unusable update feed from being published accidentally.
