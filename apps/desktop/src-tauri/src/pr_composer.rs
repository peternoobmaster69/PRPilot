use crate::types::{AnalysisResult, ChangedFile, PullRequestDraft};
use std::collections::BTreeMap;

pub fn compose(analysis: &AnalysisResult) -> PullRequestDraft {
    let repo = &analysis.repository;
    let title = branch_title(&repo.current_branch);
    let categories = analysis
        .changed_files
        .iter()
        .fold(BTreeMap::<&str, usize>::new(), |mut counts, file| {
            *counts.entry(&file.category).or_default() += 1;
            counts
        })
        .into_iter()
        .map(|(category, count)| format!("{count} {category}"))
        .collect::<Vec<_>>()
        .join(", ");
    let changes = if analysis.commits.is_empty() {
        "- No commit summaries were available.".into()
    } else {
        analysis
            .commits
            .iter()
            .map(|commit| format!("- {}", commit.subject))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let symbols = if analysis.changed_symbols.is_empty() {
        "- No JavaScript/TypeScript declarations overlapped changed lines.".into()
    } else {
        analysis
            .changed_symbols
            .iter()
            .take(15)
            .map(|symbol| {
                format!(
                    "- `{}` {} `{}` in `{}`:{}",
                    if symbol.exported {
                        "exported"
                    } else {
                        "internal"
                    },
                    symbol.kind,
                    symbol.name,
                    symbol.file_path,
                    symbol.start_line
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let risks = if analysis.findings.is_empty() {
        "- No deterministic risks detected.".into()
    } else {
        analysis
            .findings
            .iter()
            .map(|finding| format!("- **{}:** {}", finding.severity, finding.title))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let tests = if analysis.test_runs.is_empty() {
        "- [ ] Tests not run in PRPilot yet.".into()
    } else {
        analysis
            .test_runs
            .iter()
            .map(|run| {
                format!(
                    "- [{}] `{}` — {}",
                    if run.status == "passed" { "x" } else { " " },
                    run.command,
                    run.status
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let rollback = if analysis
        .changed_files
        .iter()
        .any(|file| file.category == "migration")
    {
        "Revert the application commit and follow the migration's documented rollback or forward-fix procedure."
    } else {
        "Revert this PR and redeploy the previous known-good revision."
    };
    let category_summary = if categories.is_empty() {
        "no detected categories"
    } else {
        &categories
    };
    let body = format!(
        "## Summary\n\nPrepare `{}` for merge into `{}`. This branch changes {} files (+{} −{}) across {}.\n\n\
         ## Changes\n\n{}\n\n\
         ### Changed symbols\n\n{}\n\n\
         ## File inventory\n\n{}\n\n\
         ## Risks\n\n{}\n\n\
         ## Test evidence\n\n{}\n\n\
         ## Reviewer notes\n\n- Readiness: **{}** ({}/100)\n- Focus review on the findings and sensitive paths listed above.\n\n\
         ## Rollback plan\n\n{}\n",
        repo.current_branch,
        repo.base_branch,
        analysis.changed_files.len(),
        analysis.additions,
        analysis.deletions,
        category_summary,
        changes,
        symbols,
        file_inventory(&analysis.changed_files),
        risks,
        tests,
        analysis.verdict.replace('_', " "),
        analysis.readiness_score,
        rollback
    );
    PullRequestDraft {
        id: if analysis.draft.id.is_empty() {
            uuid::Uuid::new_v4().to_string()
        } else {
            analysis.draft.id.clone()
        },
        title,
        body,
        updated_at: chrono::Utc::now().to_rfc3339(),
    }
}

pub fn file_inventory(files: &[ChangedFile]) -> String {
    if files.is_empty() {
        return "- No changed files detected.".into();
    }
    files
        .iter()
        .map(|file| {
            format!(
                "- `{}` — {} {} (+{} −{})",
                file.path, file.status, file.category, file.additions, file.deletions
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn branch_title(branch: &str) -> String {
    let clean = branch
        .split('/')
        .next_back()
        .unwrap_or(branch)
        .replace(['-', '_'], " ");
    let mut chars = clean.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "Update branch".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_inventory_includes_every_file_and_diff_stat() {
        let files = vec![
            changed_file("src/app.ts", "modified", 8, 3),
            changed_file("README.md", "added", 12, 0),
        ];
        let inventory = file_inventory(&files);
        assert!(inventory.contains("`src/app.ts` — modified source (+8 −3)"));
        assert!(inventory.contains("`README.md` — added source (+12 −0)"));
        assert_eq!(inventory.lines().count(), files.len());
    }

    fn changed_file(path: &str, status: &str, additions: i64, deletions: i64) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            status: status.into(),
            additions,
            deletions,
            extension: String::new(),
            category: "source".into(),
            risk_signals: Vec::new(),
        }
    }
}
