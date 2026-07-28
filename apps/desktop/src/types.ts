export type Severity = "blocking" | "high" | "medium" | "low";
export type Verdict = "ready" | "ready_with_notes" | "risky" | "not_ready";
export type Screen = "overview" | "risks" | "tests" | "draft" | "branches" | "settings";

export interface RepositoryInfo {
  id: string;
  path: string;
  name: string;
  currentBranch: string;
  baseBranch: string;
  ahead: number;
  behind: number;
  hasUncommittedChanges: boolean;
  remoteUrl?: string;
}

export interface ChangedFile {
  path: string;
  status: "added" | "modified" | "deleted" | "renamed";
  additions: number;
  deletions: number;
  extension: string;
  category: string;
  riskSignals: string[];
}

export interface DiffLine {
  kind: "header" | "hunk" | "context" | "addition" | "deletion" | "meta";
  oldLine: number | null;
  newLine: number | null;
  content: string;
}

export interface FileDiff {
  path: string;
  isBinary: boolean;
  truncated: boolean;
  lines: DiffLine[];
}

export interface CommitInfo {
  hash: string;
  subject: string;
  author: string;
}

export interface ChangedSymbol {
  filePath: string;
  name: string;
  kind: "function" | "class" | "method" | "interface" | "type" | "enum" | "route" | "suite" | "test";
  startLine: number;
  endLine: number;
  exported: boolean;
}

export interface BranchInfo {
  name: string;
  fullName: string;
  kind: "local" | "remote";
  isCurrent: boolean;
  isDefault: boolean;
  upstream?: string;
  lastCommitHash: string;
  lastCommitSubject: string;
  lastCommitAuthor: string;
  lastCommitAt: string;
}

export interface TimelineCommit {
  hash: string;
  shortHash: string;
  parentHashes: string[];
  references: string[];
  subject: string;
  author: string;
  committedAt: string;
}

export interface AnalysisHistoryItem {
  id: string;
  branchName: string;
  baseBranch: string;
  createdAt: string;
  verdict: Verdict;
  readinessScore: number;
  changedFileCount: number;
  changedSymbolCount: number;
  findingCount: number;
  passedTestCount: number;
  failedTestCount: number;
}

export interface Finding {
  id: string;
  ruleId: string;
  title: string;
  category: string;
  severity: Severity;
  message: string;
  evidence: string;
  recommendation: string;
  filePath?: string;
  scoreImpact: number;
}

export interface ScoreItem {
  label: string;
  impact: number;
  findingId?: string;
}

export interface TestCommand {
  command: string;
  label: string;
  source: string;
}

export interface TestRunResult {
  id: string;
  command: string;
  status: "passed" | "failed" | "cancelled" | "timeout";
  exitCode?: number;
  durationMs: number;
  stdout: string;
  stderr: string;
  createdAt: string;
}

export interface PullRequestDraft {
  id: string;
  title: string;
  body: string;
  updatedAt: string;
}

export interface AnalysisResult {
  id: string;
  repository: RepositoryInfo;
  createdAt: string;
  verdict: Verdict;
  readinessScore: number;
  additions: number;
  deletions: number;
  changedFiles: ChangedFile[];
  changedSymbols: ChangedSymbol[];
  commits: CommitInfo[];
  findings: Finding[];
  scoreBreakdown: ScoreItem[];
  suggestedTests: TestCommand[];
  testRuns: TestRunResult[];
  draft: PullRequestDraft;
}

export interface AppSettings {
  aiEnabled: boolean;
  aiEndpoint: string;
  aiModel: string;
  aiApiFormat: "responses" | "chatCompletions";
  aiAuthScheme: "bearer" | "apiKey" | "xApiKey" | "custom" | "none";
  aiAuthHeader: string;
  aiAuthPrefix: string;
  githubTokenConfigured: boolean;
  aiKeyConfigured: boolean;
  shareDiffHunks: boolean;
}

export interface CreatePrInput {
  analysisId: string;
  title: string;
  body: string;
  draft: boolean;
}
