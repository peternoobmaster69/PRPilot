use crate::{
    git_analyzer,
    types::{AnalysisResult, CreatePrInput},
};
use serde_json::{json, Value};

pub fn create_pull_request(
    analysis: &AnalysisResult,
    input: &CreatePrInput,
    token: &str,
) -> Result<String, String> {
    if !git_analyzer::remote_branch_exists(&analysis.repository, token)? {
        return Err(format!(
            "Branch '{}' was not found on origin. Approve the push from the PR Draft screen, or push it from your terminal or IDE, then try again.",
            analysis.repository.current_branch
        ));
    }
    let remote = git_analyzer::origin_url(&analysis.repository)
        .ok_or_else(|| "This repository has no origin remote.".to_string())?;
    let (owner, repo) = parse_github_remote(&remote)?;
    let endpoint = format!("https://api.github.com/repos/{owner}/{repo}/pulls");
    let response = reqwest::blocking::Client::new()
        .post(endpoint)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "PRPilot/0.1")
        .bearer_auth(token)
        .json(&json!({
            "title": input.title,
            "body": input.body,
            "head": analysis.repository.current_branch,
            "base": analysis.repository.base_branch,
            "draft": input.draft
        }))
        .send()
        .map_err(|error| format!("Could not contact GitHub: {error}"))?;
    let status = response.status();
    let payload: Value = response
        .json()
        .map_err(|error| format!("GitHub returned invalid JSON: {error}"))?;
    if !status.is_success() {
        let message = payload
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Unknown GitHub error");
        return Err(format!(
            "GitHub rejected the pull request ({status}): {message}"
        ));
    }
    payload
        .get("html_url")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "GitHub created the pull request but did not return its URL.".to_string())
}

pub fn resolve_github_repository(value: &str, token: &str) -> Result<String, String> {
    let (owner, repo) = parse_github_remote(value.trim())?;
    let endpoint = format!("https://api.github.com/repos/{owner}/{repo}");
    let response = reqwest::blocking::Client::new()
        .get(endpoint)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", "PRPilot/0.1")
        .bearer_auth(token)
        .send()
        .map_err(|error| format!("Could not contact GitHub: {error}"))?;
    let status = response.status();
    let payload: Value = response
        .json()
        .map_err(|error| format!("GitHub returned invalid JSON: {error}"))?;
    if !status.is_success() {
        let message = payload
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("Unknown GitHub error");
        return Err(format!(
            "GitHub could not access repository '{owner}/{repo}' ({status}): {message}. Confirm the repository exists and the stored token has access."
        ));
    }
    payload
        .get("clone_url")
        .and_then(Value::as_str)
        .filter(|url| url.starts_with("https://github.com/"))
        .map(str::to_string)
        .ok_or_else(|| "GitHub did not return a valid HTTPS clone URL.".to_string())
}

fn parse_github_remote(remote: &str) -> Result<(String, String), String> {
    let path = if let Some(value) = remote.strip_prefix("git@github.com:") {
        value.to_string()
    } else if !remote.contains("://") {
        remote.to_string()
    } else {
        let url = url::Url::parse(remote).map_err(|_| {
            "Enter a GitHub repository as OWNER/REPOSITORY or an HTTPS GitHub URL.".to_string()
        })?;
        if url.host_str() != Some("github.com") {
            return Err("The origin remote is not hosted on github.com.".into());
        }
        url.path().trim_start_matches('/').to_string()
    };
    let clean = path.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = clean.split('/');
    let owner = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Could not read the GitHub owner from origin.".to_string())?;
    let repo = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Could not read the GitHub repository from origin.".to_string())?;
    if parts.next().is_some() {
        return Err("Enter a GitHub repository as OWNER/REPOSITORY or an HTTPS GitHub URL.".into());
    }
    Ok((owner.into(), repo.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_https_and_ssh_remotes() {
        assert_eq!(
            parse_github_remote("https://github.com/openai/example.git").unwrap(),
            ("openai".into(), "example".into())
        );
        assert_eq!(
            parse_github_remote("git@github.com:openai/example.git").unwrap(),
            ("openai".into(), "example".into())
        );
        assert_eq!(
            parse_github_remote("openai/example").unwrap(),
            ("openai".into(), "example".into())
        );
    }
}
