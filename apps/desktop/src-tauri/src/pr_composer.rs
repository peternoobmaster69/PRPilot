use crate::types::{AnalysisResult, PullRequestDraft};

pub fn compose(analysis: &AnalysisResult) -> PullRequestDraft {
    let repo = &analysis.repository;
    let title = branch_title(&repo.current_branch);
    let changes = analysis
        .changed_files
        .iter()
        .take(12)
        .map(|file| format!("- `{}` — {} {}", file.path, file.status, file.category))
        .collect::<Vec<_>>()
        .join("\n");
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
    let body = format!(
        "## Summary\n\nPrepare `{}` for merge into `{}`. This branch changes {} files (+{} −{}).\n\n\
         ## Changes\n\n{}\n\n\
         ### Changed symbols\n\n{}\n\n\
         ## Risks\n\n{}\n\n\
         ## Test evidence\n\n{}\n\n\
         ## Reviewer notes\n\n- Readiness: **{}** ({}/100)\n- Focus review on the findings and sensitive paths listed above.\n\n\
         ## Rollback plan\n\n{}\n",
        repo.current_branch, repo.base_branch, analysis.changed_files.len(), analysis.additions, analysis.deletions,
        changes, symbols, risks, tests, analysis.verdict.replace('_', " "), analysis.readiness_score, rollback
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
