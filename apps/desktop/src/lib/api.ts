import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AnalysisResult,
  AppSettings,
  CreatePrInput,
  PullRequestDraft,
  RepositoryInfo,
  TestRunResult,
} from "../types";

const isTauri = () => "__TAURI_INTERNALS__" in window;

export async function chooseRepository(): Promise<RepositoryInfo | null> {
  if (!isTauri()) {
    throw new Error("Repository selection is available in the desktop app. Run `npm run tauri dev`.");
  }
  const selected = await open({ directory: true, multiple: false, title: "Choose a Git repository" });
  return selected ? invoke<RepositoryInfo>("select_repo", { path: selected }) : null;
}

export const analyzeBranch = (repositoryId: string, baseBranch?: string) =>
  invoke<AnalysisResult>("analyze_branch", { repositoryId, baseBranch });

export const loadLatestAnalysis = () => invoke<AnalysisResult | null>("get_latest_analysis");

export const runTest = (analysisId: string, command: string) =>
  invoke<TestRunResult>("run_test_command", { analysisId, command });

export const cancelTest = () => invoke<void>("cancel_test_command");

export const saveDraft = (analysisId: string, title: string, body: string) =>
  invoke<PullRequestDraft>("save_pr_draft", { analysisId, title, body });

export const regenerateDraft = (analysisId: string) =>
  invoke<PullRequestDraft>("generate_pr_draft", { analysisId });

export const createGithubPr = (input: CreatePrInput) =>
  invoke<string>("create_github_pr", { input });

export const getSettings = () => invoke<AppSettings>("get_settings");

export const saveSettings = (settings: AppSettings, githubToken?: string, aiApiKey?: string) =>
  invoke<AppSettings>("save_settings", { settings, githubToken, aiApiKey });
