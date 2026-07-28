use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryInfo {
    pub id: String,
    pub path: String,
    pub name: String,
    pub current_branch: String,
    pub base_branch: String,
    pub ahead: i64,
    pub behind: i64,
    pub has_uncommitted_changes: bool,
    pub remote_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    pub path: String,
    pub status: String,
    pub additions: i64,
    pub deletions: i64,
    pub extension: String,
    pub category: String,
    pub risk_signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: String,
    pub old_line: Option<i64>,
    pub new_line: Option<i64>,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub is_binary: bool,
    pub truncated: bool,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    pub hash: String,
    pub subject: String,
    pub author: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    pub name: String,
    pub full_name: String,
    pub kind: String,
    pub is_current: bool,
    pub is_default: bool,
    pub upstream: Option<String>,
    pub last_commit_hash: String,
    pub last_commit_subject: String,
    pub last_commit_author: String,
    pub last_commit_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineCommit {
    pub hash: String,
    pub short_hash: String,
    pub parent_hashes: Vec<String>,
    pub references: Vec<String>,
    pub subject: String,
    pub author: String,
    pub committed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisHistoryItem {
    pub id: String,
    pub branch_name: String,
    pub base_branch: String,
    pub created_at: String,
    pub verdict: String,
    pub readiness_score: i64,
    pub changed_file_count: usize,
    pub changed_symbol_count: usize,
    pub finding_count: usize,
    pub passed_test_count: usize,
    pub failed_test_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedSymbol {
    pub file_path: String,
    pub name: String,
    pub kind: String,
    pub start_line: usize,
    pub end_line: usize,
    pub exported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub rule_id: String,
    pub title: String,
    pub category: String,
    pub severity: String,
    pub message: String,
    pub evidence: String,
    pub recommendation: String,
    pub file_path: Option<String>,
    pub score_impact: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreItem {
    pub label: String,
    pub impact: i64,
    pub finding_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestCommand {
    pub command: String,
    pub label: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestRunResult {
    pub id: String,
    pub command: String,
    pub status: String,
    pub exit_code: Option<i32>,
    pub duration_ms: i64,
    pub stdout: String,
    pub stderr: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestDraft {
    pub id: String,
    pub title: String,
    pub body: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisResult {
    pub id: String,
    pub repository: RepositoryInfo,
    pub created_at: String,
    pub verdict: String,
    pub readiness_score: i64,
    pub additions: i64,
    pub deletions: i64,
    pub changed_files: Vec<ChangedFile>,
    #[serde(default)]
    pub changed_symbols: Vec<ChangedSymbol>,
    pub commits: Vec<CommitInfo>,
    pub findings: Vec<Finding>,
    pub score_breakdown: Vec<ScoreItem>,
    pub suggested_tests: Vec<TestCommand>,
    pub test_runs: Vec<TestRunResult>,
    pub draft: PullRequestDraft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub ai_enabled: bool,
    pub ai_endpoint: String,
    pub ai_model: String,
    pub ai_api_format: String,
    pub ai_auth_scheme: String,
    pub ai_auth_header: String,
    pub ai_auth_prefix: String,
    pub github_token_configured: bool,
    pub ai_key_configured: bool,
    pub share_diff_hunks: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            ai_enabled: false,
            ai_endpoint: "https://api.openai.com/v1".into(),
            ai_model: "gpt-5.6-terra".into(),
            ai_api_format: "responses".into(),
            ai_auth_scheme: "bearer".into(),
            ai_auth_header: "Authorization".into(),
            ai_auth_prefix: String::new(),
            github_token_configured: false,
            ai_key_configured: false,
            share_diff_hunks: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePrInput {
    pub analysis_id: String,
    pub title: String,
    pub body: String,
    pub draft: bool,
}
