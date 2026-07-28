use crate::types::{
    BranchInfo, ChangedFile, CommitInfo, DiffLine, FileDiff, RepositoryInfo, TimelineCommit,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
};

pub fn inspect_repository(
    path: &Path,
    preferred_base: Option<&str>,
) -> Result<RepositoryInfo, String> {
    if !path.exists() {
        return Err(format!(
            "The selected folder no longer exists: {}",
            path.display()
        ));
    }
    if !path.is_dir() {
        return Err(format!(
            "The selected path is not a folder: {}",
            path.display()
        ));
    }
    let root = git(path, &["rev-parse", "--show-toplevel"]).map_err(|error| {
        if error.to_lowercase().contains("not a git repository") {
            format!(
                "'{}' is not a Git repository. Choose a folder containing a valid .git directory, or initialize this folder with `git init` first.",
                path.display()
            )
        } else {
            error
        }
    })?;
    let root = PathBuf::from(root.trim())
        .canonicalize()
        .map_err(|error| format!("Could not resolve repository path: {error}"))?;
    let current_branch = git(&root, &["branch", "--show-current"])?;
    let current_branch = current_branch.trim();
    if current_branch.is_empty() {
        return Err(
            "Detached HEAD is not supported yet. Check out a branch before analyzing.".into(),
        );
    }
    let base_branch = resolve_base(&root, preferred_base)?;
    let (behind, ahead) = ahead_behind(&root, &base_branch)?;
    let status = git(&root, &["status", "--porcelain=v1"])?;
    let remote_url =
        git_optional(&root, &["remote", "get-url", "origin"]).map(|value| value.trim().to_string());
    let name = root
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("repository")
        .to_string();
    let path_string = root.to_string_lossy().to_string();
    let id = uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, path_string.as_bytes()).to_string();
    Ok(RepositoryInfo {
        id,
        path: path_string,
        name,
        current_branch: current_branch.into(),
        base_branch,
        ahead,
        behind,
        has_uncommitted_changes: !status.trim().is_empty(),
        remote_url,
    })
}

pub fn changed_files(repository: &RepositoryInfo) -> Result<Vec<ChangedFile>, String> {
    let root = Path::new(&repository.path);
    let range = format!("{}...HEAD", repository.base_branch);
    let statuses = git(root, &["diff", "--name-status", "--find-renames", &range])?;
    let stats = git(root, &["diff", "--numstat", "--find-renames", &range])?;
    let mut numbers: HashMap<String, (i64, i64)> = HashMap::new();
    for line in stats.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 3 {
            let path = normalize_rename_path(parts[2..].join("\t").as_str());
            numbers.insert(
                path,
                (parts[0].parse().unwrap_or(0), parts[1].parse().unwrap_or(0)),
            );
        }
    }
    let mut files = Vec::new();
    for line in statuses.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 2 {
            continue;
        }
        let code = parts[0];
        let path = if code.starts_with('R') && parts.len() >= 3 {
            parts[2]
        } else {
            parts[1]
        }
        .replace('\\', "/");
        let status = match code.chars().next().unwrap_or('M') {
            'A' => "added",
            'D' => "deleted",
            'R' => "renamed",
            _ => "modified",
        };
        let (additions, deletions) = numbers.get(&path).copied().unwrap_or_default();
        let extension = Path::new(&path)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_lowercase();
        let category = classify(&path);
        let risk_signals = signals(&path, &category);
        files.push(ChangedFile {
            path,
            status: status.into(),
            additions,
            deletions,
            extension,
            category,
            risk_signals,
        });
    }
    Ok(files)
}

pub fn commits(repository: &RepositoryInfo) -> Result<Vec<CommitInfo>, String> {
    let range = format!("{}..HEAD", repository.base_branch);
    let output = git(
        Path::new(&repository.path),
        &["log", "--format=%h%x1f%s%x1f%an%x1e", &range],
    )?;
    Ok(output
        .split('\x1e')
        .filter_map(|record| {
            let parts: Vec<&str> = record.trim().split('\x1f').collect();
            (parts.len() == 3).then(|| CommitInfo {
                hash: parts[0].to_string(),
                subject: parts[1].to_string(),
                author: parts[2].to_string(),
            })
        })
        .collect())
}

pub fn branches(repository: &RepositoryInfo) -> Result<Vec<BranchInfo>, String> {
    let output = git(
        Path::new(&repository.path),
        &[
            "for-each-ref",
            "--sort=-authordate",
            "--format=%(refname)%1f%(refname:short)%1f%(objectname:short)%1f%(subject)%1f%(authorname)%1f%(authordate:iso-strict)%1f%(upstream:short)%1f%(symref)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;
    let mut branches = output
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split('\x1f').collect();
            if parts.len() != 8 || !parts[7].is_empty() || parts[1].ends_with("/HEAD") {
                return None;
            }
            let kind = if parts[0].starts_with("refs/remotes/") {
                "remote"
            } else {
                "local"
            };
            Some(BranchInfo {
                name: parts[1].to_string(),
                full_name: parts[0].to_string(),
                kind: kind.into(),
                is_current: kind == "local" && parts[1] == repository.current_branch,
                is_default: parts[1] == repository.base_branch
                    || parts[1] == format!("origin/{}", repository.base_branch),
                upstream: (!parts[6].is_empty()).then(|| parts[6].to_string()),
                last_commit_hash: parts[2].to_string(),
                last_commit_subject: parts[3].to_string(),
                last_commit_author: parts[4].to_string(),
                last_commit_at: parts[5].to_string(),
            })
        })
        .collect::<Vec<_>>();
    branches.sort_by(|left, right| {
        right
            .is_current
            .cmp(&left.is_current)
            .then(right.is_default.cmp(&left.is_default))
            .then(right.last_commit_at.cmp(&left.last_commit_at))
            .then(left.name.cmp(&right.name))
    });
    Ok(branches)
}

pub fn timeline(
    repository: &RepositoryInfo,
    branch_full_name: Option<&str>,
    limit: usize,
) -> Result<Vec<TimelineCommit>, String> {
    let selected_ref = match branch_full_name {
        Some(reference) => {
            let known = branches(repository)?
                .into_iter()
                .any(|branch| branch.full_name == reference);
            if !known {
                return Err(
                    "The selected branch no longer exists. Refresh the branch list.".into(),
                );
            }
            Some(reference)
        }
        None => None,
    };
    let limit = limit.clamp(20, 500).to_string();
    let mut arguments = vec![
        "log",
        "--topo-order",
        "--date-order",
        "-n",
        &limit,
        "--pretty=format:%H%x1f%h%x1f%P%x1f%D%x1f%an%x1f%aI%x1f%s%x1e",
    ];
    if let Some(reference) = selected_ref {
        arguments.push(reference);
    } else {
        arguments.push("--all");
    }
    let output = git(Path::new(&repository.path), &arguments)?;
    Ok(output
        .split('\x1e')
        .filter_map(|record| {
            let parts: Vec<&str> = record.trim().split('\x1f').collect();
            (parts.len() == 7).then(|| TimelineCommit {
                hash: parts[0].to_string(),
                short_hash: parts[1].to_string(),
                parent_hashes: parts[2].split_whitespace().map(str::to_string).collect(),
                references: parts[3]
                    .split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
                    .collect(),
                author: parts[4].to_string(),
                committed_at: parts[5].to_string(),
                subject: parts[6].to_string(),
            })
        })
        .collect())
}

pub fn compact_diff(repository: &RepositoryInfo, max_chars: usize) -> Result<String, String> {
    let range = format!("{}...HEAD", repository.base_branch);
    let output = git(
        Path::new(&repository.path),
        &["diff", "--unified=3", "--no-ext-diff", &range],
    )?;
    let redacted = redact(&output);
    Ok(redacted.chars().take(max_chars).collect())
}

pub fn file_diff(repository: &RepositoryInfo, path: &str) -> Result<FileDiff, String> {
    let range = format!("{}...{}", repository.base_branch, repository.current_branch);
    let rename_source = rename_source_path(repository, &range, path)?;
    let mut arguments = vec![
        "diff",
        "--no-ext-diff",
        "--no-color",
        "--unified=3",
        "--find-renames",
        &range,
        "--",
        path,
    ];
    if let Some(source) = rename_source.as_deref() {
        arguments.push(source);
    }
    let output = git(Path::new(&repository.path), &arguments)?;
    Ok(parse_file_diff(path, &output, 5_000))
}

fn rename_source_path(
    repository: &RepositoryInfo,
    range: &str,
    destination: &str,
) -> Result<Option<String>, String> {
    let statuses = git(
        Path::new(&repository.path),
        &["diff", "--name-status", "--find-renames", range],
    )?;
    Ok(statuses.lines().find_map(|line| {
        let parts = line.split('\t').collect::<Vec<_>>();
        (parts.len() >= 3
            && parts[0].starts_with('R')
            && parts[2].replace('\\', "/") == destination)
            .then(|| parts[1].replace('\\', "/"))
    }))
}

fn parse_file_diff(path: &str, output: &str, max_lines: usize) -> FileDiff {
    let hunk_pattern =
        regex::Regex::new(r"^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@").expect("valid hunk regex");
    let all_lines = output.lines().collect::<Vec<_>>();
    let truncated = all_lines.len() > max_lines;
    let is_binary = all_lines
        .iter()
        .any(|line| line.starts_with("Binary files ") || line.starts_with("GIT binary patch"));
    let mut old_line = 0_i64;
    let mut new_line = 0_i64;
    let mut in_hunk = false;
    let mut lines = Vec::with_capacity(all_lines.len().min(max_lines));

    for line in all_lines.into_iter().take(max_lines) {
        let (kind, old_number, new_number, content) =
            if let Some(captures) = hunk_pattern.captures(line) {
                old_line = captures[1].parse().unwrap_or(0);
                new_line = captures[2].parse().unwrap_or(0);
                in_hunk = true;
                ("hunk", None, None, line)
            } else if in_hunk && line.starts_with('+') && !line.starts_with("+++") {
                let number = new_line;
                new_line += 1;
                ("addition", None, Some(number), &line[1..])
            } else if in_hunk && line.starts_with('-') && !line.starts_with("---") {
                let number = old_line;
                old_line += 1;
                ("deletion", Some(number), None, &line[1..])
            } else if in_hunk && line.starts_with(' ') {
                let previous = old_line;
                let current = new_line;
                old_line += 1;
                new_line += 1;
                ("context", Some(previous), Some(current), &line[1..])
            } else if line.starts_with("\\ No newline") {
                ("meta", None, None, line)
            } else {
                ("header", None, None, line)
            };
        lines.push(DiffLine {
            kind: kind.into(),
            old_line: old_number,
            new_line: new_number,
            content: content.into(),
        });
    }

    FileDiff {
        path: path.into(),
        is_binary,
        truncated,
        lines,
    }
}

pub fn remote_branch_exists(repository: &RepositoryInfo) -> Result<bool, String> {
    let remote_reference = format!("refs/heads/{}", repository.current_branch);
    let output = Command::new("git")
        .current_dir(&repository.path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "ls-remote",
            "--exit-code",
            "--heads",
            "origin",
            &remote_reference,
        ])
        .output()
        .map_err(|error| format!("Could not run Git: {error}"))?;
    if output.status.success() {
        return Ok(true);
    }
    if output.status.code() == Some(2) {
        return Ok(false);
    }
    let details = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "Could not check branch '{}' on origin. Verify the remote and authenticate Git Credential Manager or your SSH agent, then retry. {}",
        repository.current_branch,
        details.trim()
    ))
}

pub fn push_current_branch(repository: &RepositoryInfo) -> Result<(), String> {
    let root = Path::new(&repository.path);
    let current_branch = git(root, &["branch", "--show-current"])?;
    if current_branch.trim() != repository.current_branch {
        return Err(format!(
            "The checked-out branch changed from '{}' to '{}'. Re-analyze before pushing.",
            repository.current_branch,
            current_branch.trim()
        ));
    }
    git(root, &["remote", "get-url", "origin"])
        .map_err(|_| "This repository has no origin remote to push to.".to_string())?;
    git(
        root,
        &["check-ref-format", "--branch", &repository.current_branch],
    )
    .map_err(|_| "The current branch name is not safe to push.".to_string())?;
    if remote_branch_exists(repository)? {
        return Ok(());
    }

    let refspec = format!("HEAD:refs/heads/{}", repository.current_branch);
    let output = Command::new("git")
        .current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["push", "--set-upstream", "origin", &refspec])
        .output()
        .map_err(|error| format!("Could not start Git push: {error}"))?;
    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Git could not push branch '{}'. Authenticate Git Credential Manager or your SSH agent, confirm you have repository write access, and retry. {}",
            repository.current_branch,
            details.trim()
        ));
    }
    Ok(())
}

fn resolve_base(root: &Path, preferred: Option<&str>) -> Result<String, String> {
    if let Some(base) = preferred.filter(|value| !value.trim().is_empty()) {
        if ref_exists(root, base) {
            return Ok(base.to_string());
        }
    }
    if let Some(symbolic) = git_optional(
        root,
        &[
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ],
    ) {
        let base = symbolic.trim().trim_start_matches("origin/");
        if ref_exists(root, base) {
            return Ok(base.to_string());
        }
    }
    for candidate in ["main", "master"] {
        if ref_exists(root, candidate) {
            return Ok(candidate.into());
        }
    }
    Err("Could not detect main or master. Create a base branch or select a repository with a default branch.".into())
}

fn ahead_behind(root: &Path, base: &str) -> Result<(i64, i64), String> {
    let range = format!("{base}...HEAD");
    let output = git(root, &["rev-list", "--left-right", "--count", &range])?;
    let parts: Vec<&str> = output.split_whitespace().collect();
    Ok((
        parts
            .first()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0),
        parts
            .get(1)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0),
    ))
}

fn ref_exists(root: &Path, reference: &str) -> bool {
    Command::new("git")
        .current_dir(root)
        .args(["rev-parse", "--verify", "--quiet", reference])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|error| {
            format!("Could not run Git. Make sure it is installed and on PATH: {error}")
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Git command failed: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn git_optional(root: &Path, args: &[&str]) -> Option<String> {
    git(root, args).ok()
}

fn normalize_rename_path(path: &str) -> String {
    if let (Some(open), Some(close)) = (path.find('{'), path.find('}')) {
        let inside = &path[open + 1..close];
        if let Some((_, destination)) = inside.split_once(" => ") {
            return format!("{}{}{}", &path[..open], destination, &path[close + 1..])
                .replace('\\', "/");
        }
    }
    path.split('\t')
        .next_back()
        .unwrap_or(path)
        .replace('\\', "/")
}

fn classify(path: &str) -> String {
    let value = path.to_lowercase();
    if value.contains("/migrations/")
        || value.starts_with("migrations/")
        || value.contains("/migration/")
    {
        "migration"
    } else if value.starts_with(".github/workflows/") || value.contains("/.github/workflows/") {
        "ci"
    } else if is_test(&value) {
        "test"
    } else if value == "package.json"
        || value.ends_with("lock.yaml")
        || value.ends_with("package-lock.json")
        || value.ends_with("yarn.lock")
    {
        "dependency"
    } else if value == ".env.example"
        || value.contains("/config/")
        || value.ends_with(".config.js")
        || value.ends_with(".config.ts")
    {
        "config"
    } else if value == "readme.md" || value.starts_with("docs/") || value.ends_with(".md") {
        "documentation"
    } else if [
        "ts", "tsx", "js", "jsx", "mjs", "cjs", "rs", "py", "go", "java", "cs",
    ]
    .iter()
    .any(|ext| value.ends_with(&format!(".{ext}")))
    {
        "source"
    } else {
        "unknown"
    }
    .into()
}

fn signals(path: &str, category: &str) -> Vec<String> {
    let value = path.to_lowercase();
    let mut result = vec![];
    if ["auth", "token", "session", "password", "permission"]
        .iter()
        .any(|term| value.contains(term))
    {
        result.push("auth_related".into());
    }
    if ["route", "controller", "openapi", "swagger"]
        .iter()
        .any(|term| value.contains(term))
    {
        result.push("api_surface".into());
    }
    if category == "migration" {
        result.push("database_change".into());
    }
    if category == "dependency" {
        result.push("dependency_change".into());
    }
    if path.to_lowercase().contains(".env") {
        result.push("environment_change".into());
    }
    result
}

pub fn is_test(path: &str) -> bool {
    let path = path.replace('\\', "/").to_lowercase();
    path.contains("__tests__")
        || path.starts_with("tests/")
        || path.contains("/tests/")
        || path.contains(".test.")
        || path.contains(".spec.")
        || path.ends_with("_test.rs")
        || path.ends_with("_tests.rs")
}

fn redact(input: &str) -> String {
    let secret = regex::Regex::new(
        r#"(?i)(api[_-]?key|token|password|secret|authorization)(\s*[:=]\s*)[^\s"',]+"#,
    )
    .expect("valid redaction regex");
    secret.replace_all(input, "$1$2[REDACTED]").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_files() {
        assert_eq!(classify("src/auth/session.ts"), "source");
        assert_eq!(classify("src/auth/session.test.ts"), "test");
        assert_eq!(classify("src/integration_tests.rs"), "test");
        assert_eq!(classify("tests/application.rs"), "test");
        assert_eq!(classify(".github/workflows/ci.yml"), "ci");
        assert_eq!(classify("pnpm-lock.yaml"), "dependency");
    }

    #[test]
    fn redacts_secret_like_diff_values() {
        assert!(!redact("api_key=super-secret").contains("super-secret"));
    }

    #[test]
    fn parses_unified_diff_line_numbers() {
        let diff = parse_file_diff(
            "src/example.ts",
            "diff --git a/src/example.ts b/src/example.ts\n--- a/src/example.ts\n+++ b/src/example.ts\n@@ -2,3 +2,4 @@\n same\n-old\n+new\n+extra\n end\n",
            100,
        );
        assert_eq!(diff.lines[4].kind, "context");
        assert_eq!(diff.lines[4].old_line, Some(2));
        assert_eq!(diff.lines[5].kind, "deletion");
        assert_eq!(diff.lines[5].old_line, Some(3));
        assert_eq!(diff.lines[6].kind, "addition");
        assert_eq!(diff.lines[6].new_line, Some(3));
        assert_eq!(diff.lines[8].new_line, Some(5));
        assert!(!diff.truncated);
    }

    #[test]
    fn marks_large_diffs_as_truncated() {
        let diff = parse_file_diff("large.txt", "one\ntwo\nthree\n", 2);
        assert_eq!(diff.lines.len(), 2);
        assert!(diff.truncated);
    }
}
