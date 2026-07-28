import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import process from "node:process";

const required = ["TAURI_UPDATER_PUBKEY", "TAURI_SIGNING_PRIVATE_KEY"];
if (process.platform === "win32") {
  required.push("WINDOWS_CERTIFICATE_THUMBPRINT");
}
if (process.platform === "darwin") {
  required.push(
    "APPLE_CERTIFICATE",
    "APPLE_CERTIFICATE_PASSWORD",
    "APPLE_SIGNING_IDENTITY",
    "APPLE_ID",
    "APPLE_PASSWORD",
    "APPLE_TEAM_ID",
  );
}

const missing = required.filter((name) => !process.env[name]?.trim());
if (missing.length > 0) {
  throw new Error(`Release credentials are incomplete: ${missing.join(", ")}`);
}

const repository = process.env.GITHUB_REPOSITORY?.trim();
const endpoint = process.env.TAURI_UPDATER_ENDPOINT?.trim()
  || (repository ? `https://github.com/${repository}/releases/latest/download/latest.json` : "");
if (!endpoint) {
  throw new Error("Set TAURI_UPDATER_ENDPOINT or GITHUB_REPOSITORY before preparing a release.");
}
const parsedEndpoint = new URL(endpoint);
if (parsedEndpoint.protocol !== "https:") {
  throw new Error("TAURI_UPDATER_ENDPOINT must use HTTPS.");
}

const tag = process.env.GITHUB_REF_NAME?.trim();
const packageJson = JSON.parse(await BunlessFile("../package.json"));
const tauriConfig = JSON.parse(await BunlessFile("../apps/desktop/src-tauri/tauri.conf.json"));
if (packageJson.version !== tauriConfig.version) {
  throw new Error(`Version mismatch: package.json=${packageJson.version}, tauri.conf.json=${tauriConfig.version}`);
}
if (tag && tag !== `v${tauriConfig.version}`) {
  throw new Error(`Release tag ${tag} does not match application version v${tauriConfig.version}.`);
}

const windows = process.env.WINDOWS_CERTIFICATE_THUMBPRINT
  ? {
      certificateThumbprint: process.env.WINDOWS_CERTIFICATE_THUMBPRINT,
      digestAlgorithm: "sha256",
      timestampUrl: "http://timestamp.digicert.com",
    }
  : {};
const releaseConfig = {
  bundle: {
    createUpdaterArtifacts: true,
    windows,
  },
  plugins: {
    updater: {
      pubkey: process.env.TAURI_UPDATER_PUBKEY,
      endpoints: [endpoint],
      windows: { installMode: "passive" },
    },
  },
};
const output = resolve(import.meta.dirname, "../apps/desktop/src-tauri/tauri.release.conf.json");
mkdirSync(dirname(output), { recursive: true });
writeFileSync(output, `${JSON.stringify(releaseConfig, null, 2)}\n`, "utf8");
console.log(`Prepared signed updater configuration for ${endpoint}`);

async function BunlessFile(relativePath) {
  const { readFile } = await import("node:fs/promises");
  return readFile(resolve(import.meta.dirname, relativePath), "utf8");
}
