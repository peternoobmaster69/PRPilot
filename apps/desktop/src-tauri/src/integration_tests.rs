use crate::{code_parser, git_analyzer};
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
