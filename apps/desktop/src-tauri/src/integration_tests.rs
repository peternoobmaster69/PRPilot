use crate::{
    code_parser, db, git_analyzer,
    types::{AnalysisResult, PullRequestDraft, RepositoryInfo, TestRunResult},
};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::TempDir;

struct GitFixture {
    directory: TempDir,
}

impl GitFixture {
    fn new(base_branch: &str) -> Self {
        let fixture = Self {
            directory: tempfile::tempdir().expect("create temporary repository"),
        };
        fixture.git(&["init", "-b", base_branch]);
        fixture.git(&["config", "user.email", "prpilot-tests@example.invalid"]);
        fixture.git(&["config", "user.name", "PRPilot Tests"]);
        fixture
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.path().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create fixture directory");
        }
        fs::write(path, contents).expect("write fixture file");
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-m", message]);
    }

    fn git(&self, args: &[&str]) -> Output {
        let output = Command::new("git")
            .current_dir(self.path())
            .args(args)
            .output()
            .expect("run fixture Git command");
        assert!(
            output.status.success(),
            "git {} failed:\n{}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }
}

#[test]
fn analyzes_real_branch_diff_and_changed_symbols() {
    let fixture = GitFixture::new("main");
    fixture.write(
        "src/account.ts",
        r#"export function unchanged() {
  return 1;
}

export function changed() {
  return 1;
}
"#,
    );
    fixture.commit("base");
    fixture.git(&["switch", "-c", "feature/accounts"]);
    fixture.write(
        "src/account.ts",
        r#"export function unchanged() {
  return 1;
}

export function changed() {
  return 2;
}
"#,
    );
    fixture.write(
        "src/routes.ts",
        r#"router.post("/accounts", createAccount);
"#,
    );
    fixture.commit("change account behavior");

    let repository =
        git_analyzer::inspect_repository(fixture.path(), None).expect("inspect repository");
    assert_eq!(repository.base_branch, "main");
    assert_eq!(repository.current_branch, "feature/accounts");
    assert_eq!(repository.ahead, 1);
    assert_eq!(repository.behind, 0);

    let files = git_analyzer::changed_files(&repository).expect("read changed files");
    assert_eq!(files.len(), 2);
    assert!(files.iter().any(|file| file.path == "src/account.ts"));
    assert!(files.iter().any(|file| file.path == "src/routes.ts"));

    let diff =
        git_analyzer::file_diff(&repository, "src/account.ts").expect("read line-by-line diff");
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == "deletion" && line.content.contains("return 1")));
    assert!(diff
        .lines
        .iter()
        .any(|line| line.kind == "addition" && line.content.contains("return 2")));
    assert!(!diff.is_binary);

    let commits = git_analyzer::commits(&repository).expect("read commits");
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0].subject, "change account behavior");

    let symbols = code_parser::analyze(&repository, &files).expect("parse changed symbols");
    assert!(symbols
        .iter()
        .any(|symbol| symbol.name == "changed" && symbol.kind == "function"));
    assert!(!symbols.iter().any(|symbol| symbol.name == "unchanged"));
    assert!(symbols
        .iter()
        .any(|symbol| symbol.name == "POST /accounts" && symbol.kind == "route"));
}

#[test]
fn detects_renamed_files_from_real_git_output() {
    let fixture = GitFixture::new("main");
    fixture.write("src/old-name.ts", "export const value = 1;\n");
    fixture.commit("base");
    fixture.git(&["switch", "-c", "feature/rename"]);
    fixture.git(&["mv", "src/old-name.ts", "src/new-name.ts"]);
    fixture.commit("rename source");

    let repository =
        git_analyzer::inspect_repository(fixture.path(), None).expect("inspect repository");
    let files = git_analyzer::changed_files(&repository).expect("read changed files");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].status, "renamed");
    assert_eq!(files[0].path, "src/new-name.ts");
    let diff =
        git_analyzer::file_diff(&repository, &files[0].path).expect("read renamed file diff");
    assert!(diff
        .lines
        .iter()
        .any(|line| line.content.contains("rename from src/old-name.ts")));
    assert!(diff
        .lines
        .iter()
        .any(|line| line.content.contains("rename to src/new-name.ts")));
}

#[test]
fn pushes_a_missing_branch_to_origin_without_force() {
    let fixture = GitFixture::new("main");
    fixture.write("README.md", "# Fixture\n");
    fixture.commit("base");

    let remote = tempfile::tempdir().expect("create bare remote directory");
    let output = Command::new("git")
        .args(["init", "--bare"])
        .current_dir(remote.path())
        .output()
        .expect("initialize bare remote");
    assert!(output.status.success());
    fixture.git(&[
        "remote",
        "add",
        "origin",
        remote.path().to_str().expect("UTF-8 remote path"),
    ]);
    fixture.git(&["push", "--set-upstream", "origin", "main"]);

    fixture.git(&["switch", "-c", "feature/push"]);
    fixture.write("src/change.ts", "export const changed = true;\n");
    fixture.commit("add feature");
    let repository =
        git_analyzer::inspect_repository(fixture.path(), None).expect("inspect repository");
    let token = "github_pat_test_value";

    assert!(!git_analyzer::remote_branch_exists(&repository, token).expect("check missing branch"));
    git_analyzer::push_current_branch(&repository, token).expect("push current branch");
    assert!(git_analyzer::remote_branch_exists(&repository, token).expect("check pushed branch"));

    let remote_ref = fixture.git(&["ls-remote", "--heads", "origin", "refs/heads/feature/push"]);
    assert!(!remote_ref.stdout.is_empty());
}

#[test]
fn reports_a_missing_origin_before_checking_the_remote_branch() {
    let fixture = GitFixture::new("main");
    fixture.write("README.md", "# Fixture\n");
    fixture.commit("base");
    let repository =
        git_analyzer::inspect_repository(fixture.path(), None).expect("inspect repository");

    let error = git_analyzer::remote_branch_exists(&repository, "").expect_err("missing origin");

    assert!(error.contains("no origin remote"));
    assert!(error.contains("git remote add origin"));
}

#[test]
fn links_a_github_origin_without_storing_a_token_in_the_remote_url() {
    let fixture = GitFixture::new("main");
    fixture.write("README.md", "# Fixture\n");
    fixture.commit("base");
    let repository =
        git_analyzer::inspect_repository(fixture.path(), None).expect("inspect repository");
    let remote_url = "https://github.com/example/prpilot-fixture.git";

    git_analyzer::link_github_origin(&repository, remote_url).expect("link origin");

    assert_eq!(
        git_analyzer::origin_url(&repository).as_deref(),
        Some(remote_url)
    );
    let config = fs::read_to_string(fixture.path().join(".git/config")).expect("read git config");
    assert!(!config.contains("github_pat_"));
    assert!(!config.contains("x-access-token"));
    let replacement_error =
        git_analyzer::link_github_origin(&repository, "https://github.com/example/other.git")
            .expect_err("must not replace origin");
    assert!(replacement_error.contains("did not replace"));
}

#[test]
fn reports_detached_head_without_running_analysis() {
    let fixture = GitFixture::new("main");
    fixture.write("README.md", "# Fixture\n");
    fixture.commit("base");
    fixture.git(&["checkout", "--detach"]);

    let error = git_analyzer::inspect_repository(fixture.path(), None).unwrap_err();
    assert!(error.contains("Detached HEAD"));
}

#[test]
fn reports_missing_supported_base_branch() {
    let fixture = GitFixture::new("trunk");
    fixture.write("README.md", "# Fixture\n");
    fixture.commit("base");
    fixture.git(&["switch", "-c", "feature/work"]);

    let error = git_analyzer::inspect_repository(fixture.path(), None).unwrap_err();
    assert!(error.contains("Could not detect main or master"));
}

#[test]
fn reports_invalid_repository_with_actionable_message() {
    let directory = tempfile::tempdir().expect("create empty directory");
    let error = git_analyzer::inspect_repository(directory.path(), None).unwrap_err();
    assert!(error.contains("is not a Git repository"));
    assert!(error.contains("git init"));
}

#[test]
fn lists_branches_and_scopes_the_commit_timeline() {
    let fixture = GitFixture::new("main");
    fixture.write("README.md", "# Fixture\n");
    fixture.commit("base commit");
    fixture.git(&["switch", "-c", "feature/timeline"]);
    fixture.write("feature.txt", "feature work\n");
    fixture.commit("feature commit");

    let repository =
        git_analyzer::inspect_repository(fixture.path(), None).expect("inspect repository");
    let branches = git_analyzer::branches(&repository).expect("list branches");

    assert!(branches.iter().any(|branch| {
        branch.name == "feature/timeline" && branch.kind == "local" && branch.is_current
    }));
    assert!(branches
        .iter()
        .any(|branch| branch.name == "main" && branch.is_default));

    let all_commits =
        git_analyzer::timeline(&repository, None, 100).expect("load repository timeline");
    assert!(all_commits
        .iter()
        .any(|commit| commit.subject == "feature commit"));
    assert!(all_commits
        .iter()
        .any(|commit| commit.subject == "base commit"));

    let main_commits = git_analyzer::timeline(&repository, Some("refs/heads/main"), 100)
        .expect("load main timeline");
    assert!(main_commits
        .iter()
        .any(|commit| commit.subject == "base commit"));
    assert!(!main_commits
        .iter()
        .any(|commit| commit.subject == "feature commit"));
}

#[test]
fn rejects_a_stale_or_unknown_timeline_ref() {
    let fixture = GitFixture::new("main");
    fixture.write("README.md", "# Fixture\n");
    fixture.commit("base");
    let repository =
        git_analyzer::inspect_repository(fixture.path(), None).expect("inspect repository");

    let error = git_analyzer::timeline(&repository, Some("refs/heads/deleted"), 100).unwrap_err();
    assert!(error.contains("no longer exists"));
}

#[test]
fn persists_and_filters_analysis_history() {
    let directory = tempfile::tempdir().expect("create database directory");
    let mut connection =
        db::connect(&directory.path().join("history.sqlite")).expect("open database");

    let main = analysis_fixture("analysis-main", "main", "2026-07-27T10:00:00Z", 92);
    let feature = analysis_fixture(
        "analysis-feature",
        "feature/history",
        "2026-07-28T10:00:00Z",
        74,
    );
    db::save_analysis(&mut connection, &main).expect("save main analysis");
    db::save_analysis(&mut connection, &feature).expect("save feature analysis");

    let all = db::analysis_history(&connection, "repository-fixture", None)
        .expect("load repository history");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].id, "analysis-feature");
    assert_eq!(all[0].passed_test_count, 1);
    assert_eq!(all[0].failed_test_count, 1);

    let filtered = db::analysis_history(&connection, "repository-fixture", Some("feature/history"))
        .expect("filter branch history");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].readiness_score, 74);
    assert_eq!(
        db::analysis_by_id(&connection, "analysis-feature")
            .expect("reopen analysis")
            .repository
            .current_branch,
        "feature/history"
    );
}

fn analysis_fixture(id: &str, branch: &str, created_at: &str, score: i64) -> AnalysisResult {
    AnalysisResult {
        id: id.into(),
        repository: RepositoryInfo {
            id: "repository-fixture".into(),
            path: "C:\\fixture".into(),
            name: "fixture".into(),
            current_branch: branch.into(),
            base_branch: "main".into(),
            ahead: 0,
            behind: 0,
            has_uncommitted_changes: false,
            remote_url: None,
        },
        created_at: created_at.into(),
        verdict: "Review recommended".into(),
        readiness_score: score,
        additions: 0,
        deletions: 0,
        changed_files: Vec::new(),
        changed_symbols: Vec::new(),
        commits: Vec::new(),
        findings: Vec::new(),
        score_breakdown: Vec::new(),
        suggested_tests: Vec::new(),
        test_runs: vec![
            TestRunResult {
                id: format!("{id}-passed"),
                command: "npm test".into(),
                status: "passed".into(),
                exit_code: Some(0),
                duration_ms: 10,
                stdout: String::new(),
                stderr: String::new(),
                created_at: created_at.into(),
            },
            TestRunResult {
                id: format!("{id}-failed"),
                command: "npm run lint".into(),
                status: "failed".into(),
                exit_code: Some(1),
                duration_ms: 10,
                stdout: String::new(),
                stderr: String::new(),
                created_at: created_at.into(),
            },
        ],
        draft: PullRequestDraft {
            id: format!("{id}-draft"),
            title: "Fixture".into(),
            body: String::new(),
            updated_at: created_at.into(),
        },
    }
}
