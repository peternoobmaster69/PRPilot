import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AnalysisResult,
  AnalysisHistoryItem,
  AppSettings,
  BranchInfo,
  CreatePrInput,
  FileDiff,
  PullRequestDraft,
  RepositoryInfo,
  TestRunResult,
  TimelineCommit,
} from "../types";

export const isTauriRuntime = () => "__TAURI_INTERNALS__" in window;

export async function chooseRepository(): Promise<RepositoryInfo | null> {
  if (!isTauriRuntime()) {
    throw new Error("Repository selection is available in the desktop app. Run `npm run tauri:dev`.");
  }
  const selected = await open({ directory: true, multiple: false, title: "Choose a Git repository" });
  return selected ? invoke<RepositoryInfo>("select_repo", { path: selected }) : null;
}

export const analyzeBranch = (repositoryId: string, baseBranch?: string) =>
  invoke<AnalysisResult>("analyze_branch", { repositoryId, baseBranch });

export const loadLatestAnalysis = () => invoke<AnalysisResult | null>("get_latest_analysis");

export const listBranches = (repositoryId: string) =>
  invoke<BranchInfo[]>("list_branches", { repositoryId });

export const getCommitTimeline = (repositoryId: string, branchFullName?: string, limit = 150) =>
  invoke<TimelineCommit[]>("get_commit_timeline", { repositoryId, branchFullName, limit });

export const listAnalysisHistory = (repositoryId: string, branchName?: string) =>
  invoke<AnalysisHistoryItem[]>("list_analysis_history", { repositoryId, branchName });

export const getAnalysis = (analysisId: string) =>
  invoke<AnalysisResult>("get_analysis", { analysisId });

export const getFileDiff = (analysisId: string, filePath: string) =>
  invoke<FileDiff>("get_file_diff", { analysisId, filePath });

export const runTest = (analysisId: string, command: string) =>
  invoke<TestRunResult>("run_test_command", { analysisId, command });

export const cancelTest = () => invoke<void>("cancel_test_command");

export const saveDraft = (analysisId: string, title: string, body: string) =>
  invoke<PullRequestDraft>("save_pr_draft", { analysisId, title, body });

export const regenerateDraft = (analysisId: string) =>
  invoke<PullRequestDraft>("generate_pr_draft", { analysisId });

export const getAiContextPreview = (analysisId: string) =>
  invoke<string>("get_ai_context_preview", { analysisId });

export const getOriginUrl = (analysisId: string) =>
  invoke<string | null>("get_origin_url", { analysisId });

export const linkGithubOrigin = (analysisId: string, repository: string) =>
  invoke<string>("link_github_origin", { analysisId, repository });

export const remoteBranchExists = (analysisId: string) =>
  invoke<boolean>("remote_branch_exists", { analysisId });

export const pushCurrentBranch = (analysisId: string) =>
  invoke<void>("push_current_branch", { analysisId });

export const createGithubPr = (input: CreatePrInput) =>
  invoke<string>("create_github_pr", { input });

export const openExternalUrl = (url: string) => openUrl(url);

export const getSettings = () => invoke<AppSettings>("get_settings");

export const saveSettings = (settings: AppSettings, githubToken?: string, aiApiKey?: string) =>
  invoke<AppSettings>("save_settings", { settings, githubToken, aiApiKey });
