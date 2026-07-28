use crate::types::{ChangedFile, ChangedSymbol, Finding, ScoreItem};

pub fn evaluate(
    files: &[ChangedFile],
    symbols: &[ChangedSymbol],
    diff: &str,
) -> (Vec<Finding>, i64, String, Vec<ScoreItem>) {
    let mut findings = vec![];
    let has_source = files.iter().any(|file| file.category == "source");
    let has_tests = files.iter().any(|file| file.category == "test");
    let has_docs = files.iter().any(|file| file.category == "documentation");
    let has_change_risk_review = files.iter().any(|file| {
        file.status != "deleted"
            && file.path.replace('\\', "/").to_lowercase() == "docs/change_risk_review.md"
    });
    let has_api = symbols.iter().any(|symbol| symbol.kind == "route")
        || files.iter().any(|file| {
            file.risk_signals
                .iter()
                .any(|signal| signal == "api_surface")
        });
    let has_contract = files.iter().any(|file| {
        let value = file.path.to_lowercase();
        value.contains("openapi") || value.contains("swagger")
    });

    if has_source && !has_tests {
        push(
            &mut findings,
            "source_without_tests",
            "Source changed without tests",
            "testing",
            "high",
            "Source files changed, but the branch contains no test-file changes.",
            "At least one source file changed and no recognized JavaScript, TypeScript, or Rust test file changed.",
            "Add focused tests or record why existing coverage is sufficient.",
            None,
            -20,
        );
    }
    if !has_change_risk_review && files.iter().any(|file| file.category == "dependency") {
        let file = files
            .iter()
            .find(|file| file.category == "dependency")
            .unwrap();
        push(
            &mut findings,
            "dependency_change",
            "Dependencies changed",
            "dependency",
            "medium",
            "Dependency manifests or lockfiles changed and deserve supply-chain review.",
            &format!("Changed dependency file: {}", file.path),
            "Review package provenance, version deltas, and lockfile integrity.",
            Some(file.path.clone()),
            -10,
        );
    }
    if files.iter().any(|file| file.category == "migration") {
        let file = files
            .iter()
            .find(|file| file.category == "migration")
            .unwrap();
        push(
            &mut findings,
            "migration_change",
            "Database migration changed",
            "migration",
            "high",
            "Schema changes can be difficult to roll back and may need deployment sequencing.",
            &format!("Changed migration: {}", file.path),
            "Verify forward/backward compatibility and document a rollback procedure.",
            Some(file.path.clone()),
            -20,
        );
    }
    if !has_change_risk_review && files.iter().any(|file| file.category == "ci") {
        let file = files.iter().find(|file| file.category == "ci").unwrap();
        push(
            &mut findings,
            "ci_change",
            "CI workflow changed",
            "ci",
            "medium",
            "Automation or release behavior may change for every contributor.",
            &format!("Changed workflow: {}", file.path),
            "Review permissions, triggers, pinned actions, and secret exposure.",
            Some(file.path.clone()),
            -10,
        );
    }
    let auth_file = files.iter().find(|file| {
        file.risk_signals
            .iter()
            .any(|signal| signal == "auth_related")
    });
    if let Some(file) = auth_file {
        let local_storage =
            diff.contains("localStorage.setItem") || diff.contains("localStorage.getItem");
        push(
            &mut findings,
            if local_storage {
                "auth_token_localstorage"
            } else {
                "auth_sensitive_change"
            },
            if local_storage {
                "Auth data may use localStorage"
            } else {
                "Authentication-sensitive code changed"
            },
            "security",
            if local_storage { "blocking" } else { "high" },
            if local_storage {
                "The diff references localStorage in an authentication-sensitive path."
            } else {
                "Authentication, token, session, or permission code changed."
            },
            &format!("Security-sensitive path changed: {}", file.path),
            if local_storage {
                "Prefer httpOnly secure cookies or document why browser storage is safe here."
            } else {
                "Request a security-aware reviewer and verify authorization boundaries."
            },
            Some(file.path.clone()),
            if local_storage { -30 } else { -20 },
        );
    }
    let env_file = files
        .iter()
        .find(|file| file.path.to_lowercase().contains(".env"));
    if let Some(file) = env_file.filter(|_| !has_docs) {
        push(
            &mut findings,
            "env_without_docs",
            "Environment contract changed without docs",
            "config",
            "medium",
            "The environment-variable example changed without a documentation update.",
            &format!("Changed config: {}", file.path),
            "Document the new variable, safe defaults, and deployment requirements.",
            Some(file.path.clone()),
            -10,
        );
    }
    if has_api && !has_contract {
        let route = symbols.iter().find(|symbol| symbol.kind == "route");
        let api_file = files.iter().find(|file| {
            file.risk_signals
                .iter()
                .any(|signal| signal == "api_surface")
        });
        let evidence = route
            .map(|symbol| {
                format!(
                    "Changed route: {} at {}:{}",
                    symbol.name, symbol.file_path, symbol.start_line
                )
            })
            .or_else(|| api_file.map(|file| format!("API-related file changed: {}", file.path)))
            .unwrap_or_else(|| "API surface changed.".into());
        let file_path = route
            .map(|symbol| symbol.file_path.clone())
            .or_else(|| api_file.map(|file| file.path.clone()));
        push(
            &mut findings,
            "api_without_contract",
            "API surface changed without contract docs",
            "api",
            "medium",
            "Routes or controllers changed without an OpenAPI or Swagger update.",
            &evidence,
            "Update the API contract or confirm this is an internal-only change.",
            file_path,
            -10,
        );
    }

    let score = (100
        + findings
            .iter()
            .map(|finding| finding.score_impact)
            .sum::<i64>())
    .clamp(0, 100);
    let blocking = findings
        .iter()
        .any(|finding| finding.severity == "blocking");
    let verdict = if blocking || score < 40 {
        "not_ready"
    } else if score < 60 {
        "risky"
    } else if score < 80 {
        "ready_with_notes"
    } else {
        "ready"
    };
    let breakdown = findings
        .iter()
        .map(|finding| ScoreItem {
            label: finding.title.clone(),
            impact: finding.score_impact,
            finding_id: Some(finding.id.clone()),
        })
        .collect();
    (findings, score, verdict.into(), breakdown)
}

#[allow(clippy::too_many_arguments)]
fn push(
    findings: &mut Vec<Finding>,
    rule_id: &str,
    title: &str,
    category: &str,
    severity: &str,
    message: &str,
    evidence: &str,
    recommendation: &str,
    file_path: Option<String>,
    impact: i64,
) {
    findings.push(Finding {
        id: uuid::Uuid::new_v4().to_string(),
        rule_id: rule_id.into(),
        title: title.into(),
        category: category.into(),
        severity: severity.into(),
        message: message.into(),
        evidence: evidence.into(),
        recommendation: recommendation.into(),
        file_path,
        score_impact: impact,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_without_tests_lowers_score() {
        let files = vec![ChangedFile {
            path: "src/index.ts".into(),
            status: "modified".into(),
            additions: 2,
            deletions: 0,
            extension: "ts".into(),
            category: "source".into(),
            risk_signals: vec![],
        }];
        let (findings, score, verdict, _) = evaluate(&files, &[], "");
        assert_eq!(findings[0].rule_id, "source_without_tests");
        assert_eq!(score, 80);
        assert_eq!(verdict, "ready");
    }

    #[test]
    fn rust_integration_test_satisfies_source_test_coverage_rule() {
        let files = vec![
            ChangedFile {
                path: "src/git_analyzer.rs".into(),
                status: "modified".into(),
                additions: 2,
                deletions: 0,
                extension: "rs".into(),
                category: "source".into(),
                risk_signals: vec![],
            },
            ChangedFile {
                path: "src/integration_tests.rs".into(),
                status: "modified".into(),
                additions: 10,
                deletions: 0,
                extension: "rs".into(),
                category: "test".into(),
                risk_signals: vec![],
            },
        ];
        let (findings, _, _, _) = evaluate(&files, &[], "");
        assert!(!findings
            .iter()
            .any(|finding| finding.rule_id == "source_without_tests"));
    }

    #[test]
    fn dependency_and_ci_changes_require_a_review_record() {
        let files = vec![
            changed_file("package-lock.json", "dependency"),
            changed_file(".github/workflows/ci.yml", "ci"),
        ];
        let (findings, score, _, _) = evaluate(&files, &[], "");
        assert!(findings
            .iter()
            .any(|finding| finding.rule_id == "dependency_change"));
        assert!(findings
            .iter()
            .any(|finding| finding.rule_id == "ci_change"));
        assert_eq!(score, 80);
    }

    #[test]
    fn change_risk_review_acknowledges_dependency_and_ci_changes() {
        let files = vec![
            changed_file("package-lock.json", "dependency"),
            changed_file(".github/workflows/ci.yml", "ci"),
            changed_file("docs/CHANGE_RISK_REVIEW.md", "documentation"),
        ];
        let (findings, score, verdict, _) = evaluate(&files, &[], "");
        assert!(!findings.iter().any(|finding| {
            finding.rule_id == "dependency_change" || finding.rule_id == "ci_change"
        }));
        assert_eq!(score, 100);
        assert_eq!(verdict, "ready");
    }

    #[test]
    fn deleted_review_record_does_not_acknowledge_changes() {
        let mut review = changed_file("docs/CHANGE_RISK_REVIEW.md", "documentation");
        review.status = "deleted".into();
        let files = vec![changed_file("package-lock.json", "dependency"), review];
        let (findings, _, _, _) = evaluate(&files, &[], "");
        assert!(findings
            .iter()
            .any(|finding| finding.rule_id == "dependency_change"));
    }

    fn changed_file(path: &str, category: &str) -> ChangedFile {
        ChangedFile {
            path: path.into(),
            status: "modified".into(),
            additions: 1,
            deletions: 0,
            extension: path.rsplit('.').next().unwrap_or("").into(),
            category: category.into(),
            risk_signals: vec![],
        }
    }
}
