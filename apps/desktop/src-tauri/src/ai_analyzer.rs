use crate::types::{AnalysisResult, AppSettings, PullRequestDraft};
use serde_json::{json, Value};

pub fn enhance_draft(
    analysis: &AnalysisResult,
    settings: &AppSettings,
    api_key: &str,
    include_diff: Option<&str>,
) -> Result<PullRequestDraft, String> {
    let files: Vec<Value> = analysis
        .changed_files
        .iter()
        .map(|file| {
            json!({
                "path": file.path,
                "status": file.status,
                "category": file.category,
                "additions": file.additions,
                "deletions": file.deletions,
                "signals": file.risk_signals,
            })
        })
        .collect();
    let findings: Vec<Value> = analysis
        .findings
        .iter()
        .map(|finding| {
            json!({
                "title": finding.title,
                "severity": finding.severity,
                "category": finding.category,
                "evidence": finding.evidence,
                "recommendation": finding.recommendation,
            })
        })
        .collect();
    let symbols: Vec<Value> = analysis
        .changed_symbols
        .iter()
        .map(|symbol| {
            json!({
                "file": symbol.file_path,
                "name": symbol.name,
                "kind": symbol.kind,
                "lines": [symbol.start_line, symbol.end_line],
                "exported": symbol.exported,
            })
        })
        .collect();
    let context = json!({
        "repository": analysis.repository.name,
        "base_branch": analysis.repository.base_branch,
        "current_branch": analysis.repository.current_branch,
        "readiness_score": analysis.readiness_score,
        "changed_files": files,
        "changed_symbols": symbols,
        "deterministic_findings": findings,
        "commits": analysis.commits,
        "selected_redacted_diff": include_diff,
    });
    let schema = json!({
        "type": "object",
        "properties": {
            "title": { "type": "string" },
            "body": { "type": "string" }
        },
        "required": ["title", "body"],
        "additionalProperties": false
    });
    let request = json!({
        "model": settings.ai_model,
        "store": false,
        "reasoning": { "effort": "low" },
        "input": [
            {
                "role": "system",
                "content": [{
                    "type": "input_text",
                    "text": "You compose precise pull requests from deterministic local facts. Never invent tests, behavior, reviewers, or risk evidence. Return a concise title and a Markdown body with Summary, Changes, Risks, Test evidence, Reviewer notes, and Rollback plan."
                }]
            },
            {
                "role": "user",
                "content": [{ "type": "input_text", "text": serde_json::to_string(&context).map_err(|error| error.to_string())? }]
            }
        ],
        "text": {
            "format": {
                "type": "json_schema",
                "name": "pr_draft",
                "strict": true,
                "schema": schema
            }
        }
    });
    let endpoint = format!("{}/responses", settings.ai_endpoint.trim_end_matches('/'));
    let response = reqwest::blocking::Client::new()
        .post(endpoint)
        .bearer_auth(api_key)
        .json(&request)
        .send()
        .map_err(|error| format!("AI request failed: {error}"))?;
    let status = response.status();
    let payload: Value = response
        .json()
        .map_err(|error| format!("AI returned invalid JSON: {error}"))?;
    if !status.is_success() {
        let message = payload
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("Unknown provider error");
        return Err(format!(
            "AI provider rejected the request ({status}): {message}"
        ));
    }
    let text = payload
        .get("output")
        .and_then(Value::as_array)
        .and_then(|output| {
            output
                .iter()
                .find(|item| item.get("type").and_then(Value::as_str) == Some("message"))
        })
        .and_then(|message| message.get("content"))
        .and_then(Value::as_array)
        .and_then(|content| {
            content
                .iter()
                .find(|item| item.get("type").and_then(Value::as_str) == Some("output_text"))
        })
        .and_then(|item| item.get("text"))
        .and_then(Value::as_str)
        .ok_or_else(|| "AI response did not include structured output text.".to_string())?;
    let generated: Value = serde_json::from_str(text).map_err(|error| {
        format!("AI structured output did not match the expected JSON object: {error}")
    })?;
    Ok(PullRequestDraft {
        id: analysis.draft.id.clone(),
        title: generated
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or(&analysis.draft.title)
            .to_string(),
        body: generated
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or(&analysis.draft.body)
            .to_string(),
        updated_at: chrono::Utc::now().to_rfc3339(),
    })
}
