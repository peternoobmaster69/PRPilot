use crate::{
    pr_composer,
    types::{AnalysisResult, AppSettings, PullRequestDraft},
};
use reqwest::{
    blocking::{Client, RequestBuilder},
    header::HeaderName,
};
use serde_json::{json, Value};

const SYSTEM_PROMPT: &str = "You compose precise pull requests from deterministic local facts. Never invent tests, behavior, reviewers, or risk evidence. Return only a JSON object with string fields \"title\" and \"body\". Summarize the overall intent and material behavior across all supplied changes. The Markdown body must contain Summary, Changes, Risks, Test evidence, Reviewer notes, and Rollback plan. Do not add a File inventory section; PRPilot appends a verified exhaustive inventory.";

pub fn validate_settings(settings: &AppSettings) -> Result<(), String> {
    let endpoint = settings.ai_endpoint.trim();
    if endpoint.is_empty() {
        return Err("Add an AI API URL.".into());
    }
    let url =
        url::Url::parse(endpoint).map_err(|error| format!("AI API URL is invalid: {error}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err("AI API URL must use http:// or https://.".into());
    }
    if settings.ai_model.trim().is_empty() {
        return Err("Add the model name expected by your AI provider.".into());
    }
    if !matches!(
        settings.ai_api_format.as_str(),
        "responses" | "chatCompletions"
    ) {
        return Err("Choose a supported AI API format.".into());
    }
    if !matches!(
        settings.ai_auth_scheme.as_str(),
        "bearer" | "apiKey" | "xApiKey" | "custom" | "none"
    ) {
        return Err("Choose a supported API authentication method.".into());
    }
    if settings.ai_auth_scheme == "custom" {
        HeaderName::from_bytes(settings.ai_auth_header.trim().as_bytes())
            .map_err(|_| "Custom authentication header is invalid.".to_string())?;
    }
    Ok(())
}

pub fn enhance_draft(
    analysis: &AnalysisResult,
    settings: &AppSettings,
    api_key: &str,
    include_diff: Option<&str>,
) -> Result<PullRequestDraft, String> {
    validate_settings(settings)?;
    let context = context_value(analysis, include_diff);
    let user_prompt = serde_json::to_string(&context)
        .map_err(|error| format!("Could not build AI context: {error}"))?;
    let (endpoint, request) = request_payload(settings, &user_prompt)?;
    let request = apply_auth(
        Client::new().post(&endpoint).json(&request),
        settings,
        api_key,
    )?;
    let response = request
        .send()
        .map_err(|error| format!("AI request to {endpoint} failed: {error}"))?;
    let status = response.status();
    let response_text = response
        .text()
        .map_err(|error| format!("Could not read the AI response: {error}"))?;
    let payload: Value = serde_json::from_str(&response_text).map_err(|error| {
        format!(
            "AI returned invalid JSON ({error}). Response: {}",
            truncate_for_error(&response_text)
        )
    })?;
    if !status.is_success() {
        let message = payload
            .pointer("/error/message")
            .and_then(Value::as_str)
            .or_else(|| payload.get("message").and_then(Value::as_str))
            .unwrap_or("Unknown provider error");
        return Err(format!(
            "AI provider rejected the request ({status}): {message}"
        ));
    }
    let text = response_output(&payload, &settings.ai_api_format)?;
    let generated = parse_generated_json(text)?;
    let generated_body = generated
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or(&analysis.draft.body);
    let body = format!(
        "{}\n\n## File inventory\n\n{}\n",
        generated_body.trim(),
        pr_composer::file_inventory(&analysis.changed_files)
    );
    Ok(PullRequestDraft {
        id: analysis.draft.id.clone(),
        title: generated
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or(&analysis.draft.title)
            .to_string(),
        body,
        updated_at: chrono::Utc::now().to_rfc3339(),
    })
}

pub fn context_preview(
    analysis: &AnalysisResult,
    include_diff: Option<&str>,
) -> Result<String, String> {
    serde_json::to_string_pretty(&context_value(analysis, include_diff))
        .map_err(|error| format!("Could not build AI context preview: {error}"))
}

fn context_value(analysis: &AnalysisResult, include_diff: Option<&str>) -> Value {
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
    json!({
        "repository": analysis.repository.name,
        "base_branch": analysis.repository.base_branch,
        "current_branch": analysis.repository.current_branch,
        "readiness_score": analysis.readiness_score,
        "changed_files": files,
        "changed_symbols": symbols,
        "deterministic_findings": findings,
        "commits": analysis.commits,
        "selected_redacted_diff": include_diff,
    })
}

fn request_payload(settings: &AppSettings, user_prompt: &str) -> Result<(String, Value), String> {
    let endpoint = resolved_endpoint(settings)?;
    let request = match settings.ai_api_format.as_str() {
        "responses" => json!({
            "model": settings.ai_model.trim(),
            "store": false,
            "input": [
                { "role": "system", "content": [{ "type": "input_text", "text": SYSTEM_PROMPT }] },
                { "role": "user", "content": [{ "type": "input_text", "text": user_prompt }] }
            ]
        }),
        "chatCompletions" => json!({
            "model": settings.ai_model.trim(),
            "messages": [
                { "role": "system", "content": SYSTEM_PROMPT },
                { "role": "user", "content": user_prompt }
            ]
        }),
        _ => return Err("Choose a supported AI API format.".into()),
    };
    Ok((endpoint, request))
}

fn resolved_endpoint(settings: &AppSettings) -> Result<String, String> {
    let raw = settings.ai_endpoint.trim().trim_end_matches('/');
    let suffix = match settings.ai_api_format.as_str() {
        "responses" => "/responses",
        "chatCompletions" => "/chat/completions",
        _ => return Err("Choose a supported AI API format.".into()),
    };
    let endpoint = if raw.ends_with(suffix) {
        raw.to_string()
    } else if raw.ends_with("/v1") {
        format!("{raw}{suffix}")
    } else {
        raw.to_string()
    };
    Ok(endpoint)
}

fn apply_auth(
    request: RequestBuilder,
    settings: &AppSettings,
    api_key: &str,
) -> Result<RequestBuilder, String> {
    match settings.ai_auth_scheme.as_str() {
        "bearer" => Ok(request.bearer_auth(api_key)),
        "apiKey" => Ok(request.header("api-key", api_key)),
        "xApiKey" => Ok(request.header("x-api-key", api_key)),
        "custom" => {
            let header = HeaderName::from_bytes(settings.ai_auth_header.trim().as_bytes())
                .map_err(|_| "Custom authentication header is invalid.".to_string())?;
            Ok(request.header(header, format!("{}{}", settings.ai_auth_prefix, api_key)))
        }
        "none" => Ok(request),
        _ => Err("Choose a supported API authentication method.".into()),
    }
}

fn response_output<'a>(payload: &'a Value, format: &str) -> Result<&'a str, String> {
    let text = match format {
        "responses" => payload
            .get("output_text")
            .and_then(Value::as_str)
            .or_else(|| {
                payload
                    .get("output")
                    .and_then(Value::as_array)
                    .and_then(|output| {
                        output.iter().find_map(|item| {
                            item.get("content")
                                .and_then(Value::as_array)
                                .and_then(|content| {
                                    content
                                        .iter()
                                        .find_map(|part| part.get("text").and_then(Value::as_str))
                                })
                        })
                    })
            }),
        "chatCompletions" => payload
            .pointer("/choices/0/message/content")
            .and_then(Value::as_str),
        _ => None,
    };
    text.ok_or_else(|| {
        "AI response did not include generated text in the selected API format.".into()
    })
}

fn parse_generated_json(text: &str) -> Result<Value, String> {
    let without_opening_fence = text
        .trim()
        .strip_prefix("```json")
        .or_else(|| text.trim().strip_prefix("```"))
        .unwrap_or(text.trim())
        .trim();
    let trimmed = without_opening_fence
        .strip_suffix("```")
        .unwrap_or(without_opening_fence)
        .trim();
    let object = match (trimmed.find('{'), trimmed.rfind('}')) {
        (Some(start), Some(end)) if start <= end => &trimmed[start..=end],
        _ => trimmed,
    };
    let generated: Value = serde_json::from_str(object).map_err(|error| {
        format!("AI output was not the expected title/body JSON object: {error}")
    })?;
    if !generated.get("title").is_some_and(Value::is_string)
        || !generated.get("body").is_some_and(Value::is_string)
    {
        return Err("AI output must contain string fields named title and body.".into());
    }
    Ok(generated)
}

fn truncate_for_error(value: &str) -> String {
    const LIMIT: usize = 400;
    let mut chars = value.chars();
    let short: String = chars.by_ref().take(LIMIT).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        short
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_base_and_full_urls() {
        let mut settings = AppSettings::default();
        assert_eq!(
            resolved_endpoint(&settings).unwrap(),
            "https://api.openai.com/v1/responses"
        );
        settings.ai_endpoint = "https://example.test/custom/generate".into();
        assert_eq!(
            resolved_endpoint(&settings).unwrap(),
            "https://example.test/custom/generate"
        );
        settings.ai_api_format = "chatCompletions".into();
        settings.ai_endpoint = "https://example.test/v1/".into();
        assert_eq!(
            resolved_endpoint(&settings).unwrap(),
            "https://example.test/v1/chat/completions"
        );
    }

    #[test]
    fn parses_json_from_markdown_fences() {
        let value = parse_generated_json("```json\n{\"title\":\"T\",\"body\":\"B\"}\n```").unwrap();
        assert_eq!(value["title"], "T");
    }

    #[test]
    fn old_settings_json_uses_new_defaults() {
        let settings: AppSettings = serde_json::from_str(
            r#"{"aiEnabled":false,"aiEndpoint":"https://example.test/v1","aiModel":"model","githubTokenConfigured":false,"aiKeyConfigured":false,"shareDiffHunks":false}"#,
        )
        .unwrap();
        assert_eq!(settings.ai_api_format, "responses");
        assert_eq!(settings.ai_auth_scheme, "bearer");
        assert!(settings.ai_auth_prefix.is_empty());
    }
}
