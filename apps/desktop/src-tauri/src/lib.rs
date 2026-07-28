mod ai_analyzer;
mod code_parser;
mod db;
mod git_analyzer;
mod github_client;
#[cfg(test)]
mod integration_tests;
mod pr_composer;
mod rule_engine;
mod security;
mod test_runner;
mod types;

use crate::types::*;
use std::{
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
    time::Instant,
};
use tauri::{Manager, State};

struct AppState {
    database_path: std::path::PathBuf,
    running_pid: Mutex<Option<u32>>,
    selected_repository: Mutex<Option<RepositoryInfo>>,
}

#[tauri::command]
fn select_repo(state: State<AppState>, path: String) -> Result<RepositoryInfo, String> {
    let repository = git_analyzer::inspect_repository(Path::new(&path), None)?;
    *state
        .selected_repository
        .lock()
        .map_err(|_| "Repository selection lock failed.")? = Some(repository.clone());
    Ok(repository)
}

#[tauri::command]
fn analyze_branch(
    state: State<AppState>,
    repository_id: String,
    base_branch: Option<String>,
) -> Result<AnalysisResult, String> {
    let connection = db::connect(&state.database_path)?;
    let previous = db::latest_analysis(&connection)?;
    let selected = state
        .selected_repository
        .lock()
        .map_err(|_| "Repository selection lock failed.")?
        .clone();
    let repo_path = selected
        .as_ref()
        .filter(|repository| repository.id == repository_id)
        .map(|repository| repository.path.clone())
        .or_else(|| {
            previous
                .as_ref()
                .filter(|analysis| analysis.repository.id == repository_id)
                .map(|analysis| analysis.repository.path.clone())
        })
        .ok_or_else(|| "Select the repository again before analyzing it.".to_string())?;
    let repository =
        git_analyzer::inspect_repository(Path::new(&repo_path), base_branch.as_deref())?;
    build_and_save_analysis(state, repository)
}

#[tauri::command]
fn analyze_selected_path(
    state: State<AppState>,
    path: String,
    base_branch: Option<String>,
) -> Result<AnalysisResult, String> {
    let repository = git_analyzer::inspect_repository(Path::new(&path), base_branch.as_deref())?;
    build_and_save_analysis(state, repository)
}

fn build_and_save_analysis(
    state: State<AppState>,
    repository: RepositoryInfo,
) -> Result<AnalysisResult, String> {
    let files = git_analyzer::changed_files(&repository)?;
    let commits = git_analyzer::commits(&repository)?;
    let changed_symbols = code_parser::analyze(&repository, &files)?;
    let diff = git_analyzer::compact_diff(&repository, 80_000)?;
    let (findings, readiness_score, verdict, score_breakdown) =
        rule_engine::evaluate(&files, &changed_symbols, &diff);
    let additions = files.iter().map(|file| file.additions).sum();
    let deletions = files.iter().map(|file| file.deletions).sum();
    let now = chrono::Utc::now().to_rfc3339();
    let mut analysis = AnalysisResult {
        id: uuid::Uuid::new_v4().to_string(),
        repository,
        created_at: now.clone(),
        verdict,
        readiness_score,
        additions,
        deletions,
        changed_files: files,
        changed_symbols,
        commits,
        findings,
        score_breakdown,
        suggested_tests: vec![],
        test_runs: vec![],
        draft: PullRequestDraft {
            id: uuid::Uuid::new_v4().to_string(),
            title: String::new(),
            body: String::new(),
            updated_at: now,
        },
    };
    analysis.suggested_tests = test_runner::detect(&analysis.repository.path);
    analysis.draft = pr_composer::compose(&analysis);

    let mut connection = db::connect(&state.database_path)?;
    let settings = db::load_settings(&connection)?;
    if settings.ai_enabled {
        let api_key = ai_api_key(&settings)?;
        let selected_diff = settings.share_diff_hunks.then_some(diff.as_str());
        analysis.draft = ai_analyzer::enhance_draft(&analysis, &settings, &api_key, selected_diff)?;
    }
    db::save_analysis(&mut connection, &analysis)?;
    Ok(analysis)
}

#[tauri::command]
fn get_latest_analysis(state: State<AppState>) -> Result<Option<AnalysisResult>, String> {
    db::latest_analysis(&db::connect(&state.database_path)?)
}

#[tauri::command]
fn list_branches(state: State<AppState>, repository_id: String) -> Result<Vec<BranchInfo>, String> {
    let repository = resolve_repository(&state, &repository_id)?;
    git_analyzer::branches(&repository)
}

#[tauri::command]
fn get_commit_timeline(
    state: State<AppState>,
    repository_id: String,
    branch_full_name: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<TimelineCommit>, String> {
    let repository = resolve_repository(&state, &repository_id)?;
    git_analyzer::timeline(
        &repository,
        branch_full_name.as_deref(),
        limit.unwrap_or(150),
    )
}

#[tauri::command]
fn list_analysis_history(
    state: State<AppState>,
    repository_id: String,
    branch_name: Option<String>,
) -> Result<Vec<AnalysisHistoryItem>, String> {
    db::analysis_history(
        &db::connect(&state.database_path)?,
        &repository_id,
        branch_name.as_deref(),
    )
}

#[tauri::command]
fn get_analysis(state: State<AppState>, analysis_id: String) -> Result<AnalysisResult, String> {
    db::analysis_by_id(&db::connect(&state.database_path)?, &analysis_id)
}

#[tauri::command]
fn get_file_diff(
    state: State<AppState>,
    analysis_id: String,
    file_path: String,
) -> Result<FileDiff, String> {
    let analysis = db::analysis_by_id(&db::connect(&state.database_path)?, &analysis_id)?;
    let file = analysis
        .changed_files
        .iter()
        .find(|file| file.path == file_path)
        .ok_or_else(|| "This file does not belong to the selected analysis.".to_string())?;
    git_analyzer::file_diff(&analysis.repository, &file.path)
}

#[tauri::command]
fn run_test_command(
    state: State<AppState>,
    analysis_id: String,
    command: String,
) -> Result<TestRunResult, String> {
    let connection = db::connect(&state.database_path)?;
    let mut analysis = db::analysis_by_id(&connection, &analysis_id)?;
    if !analysis
        .suggested_tests
        .iter()
        .any(|suggestion| suggestion.command == command)
    {
        return Err(
            "This command was not detected from the repository. Re-analyze before running it."
                .into(),
        );
    }
    if state
        .running_pid
        .lock()
        .map_err(|_| "Test runner lock failed.")?
        .is_some()
    {
        return Err("Another command is already running.".into());
    }
    let started = Instant::now();
    #[cfg(target_os = "windows")]
    let mut process = {
        let mut process = Command::new("cmd");
        process.args(["/D", "/S", "/C", &command]);
        process
    };
    #[cfg(not(target_os = "windows"))]
    let mut process = {
        let mut process = Command::new("sh");
        process.args(["-lc", &command]);
        process
    };
    let child = process
        .current_dir(&analysis.repository.path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not start command: {error}"))?;
    *state
        .running_pid
        .lock()
        .map_err(|_| "Test runner lock failed.")? = Some(child.id());
    let output = child
        .wait_with_output()
        .map_err(|error| format!("Could not wait for command: {error}"));
    *state
        .running_pid
        .lock()
        .map_err(|_| "Test runner lock failed.")? = None;
    let output = output?;
    let limit = 200_000;
    let stdout = truncate(String::from_utf8_lossy(&output.stdout).to_string(), limit);
    let stderr = truncate(String::from_utf8_lossy(&output.stderr).to_string(), limit);
    let run = TestRunResult {
        id: uuid::Uuid::new_v4().to_string(),
        command,
        status: if output.status.success() {
            "passed"
        } else {
            "failed"
        }
        .into(),
        exit_code: output.status.code(),
        duration_ms: started.elapsed().as_millis() as i64,
        stdout,
        stderr,
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    db::add_test_run(&connection, &mut analysis, &run)?;
    Ok(run)
}

#[tauri::command]
fn cancel_test_command(state: State<AppState>) -> Result<(), String> {
    let pid = *state
        .running_pid
        .lock()
        .map_err(|_| "Test runner lock failed.")?;
    let Some(pid) = pid else { return Ok(()) };
    #[cfg(target_os = "windows")]
    let status = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .status();
    #[cfg(not(target_os = "windows"))]
    let status = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();
    status.map_err(|error| format!("Could not cancel command: {error}"))?;
    Ok(())
}

#[tauri::command]
fn save_pr_draft(
    state: State<AppState>,
    analysis_id: String,
    title: String,
    body: String,
) -> Result<PullRequestDraft, String> {
    let connection = db::connect(&state.database_path)?;
    let mut analysis = db::analysis_by_id(&connection, &analysis_id)?;
    db::save_draft(&connection, &mut analysis, title, body)
}

#[tauri::command]
fn generate_pr_draft(
    state: State<AppState>,
    analysis_id: String,
) -> Result<PullRequestDraft, String> {
    let connection = db::connect(&state.database_path)?;
    let mut analysis = db::analysis_by_id(&connection, &analysis_id)?;
    let mut draft = pr_composer::compose(&analysis);
    let settings = db::load_settings(&connection)?;
    if settings.ai_enabled {
        let api_key = ai_api_key(&settings)?;
        let diff = settings
            .share_diff_hunks
            .then(|| git_analyzer::compact_diff(&analysis.repository, 80_000))
            .transpose()?;
        draft = ai_analyzer::enhance_draft(&analysis, &settings, &api_key, diff.as_deref())?;
    }
    db::save_draft(&connection, &mut analysis, draft.title, draft.body)
}

#[tauri::command]
fn get_ai_context_preview(state: State<AppState>, analysis_id: String) -> Result<String, String> {
    let connection = db::connect(&state.database_path)?;
    let analysis = db::analysis_by_id(&connection, &analysis_id)?;
    let settings = db::load_settings(&connection)?;
    let diff = settings
        .share_diff_hunks
        .then(|| git_analyzer::compact_diff(&analysis.repository, 80_000))
        .transpose()?;
    ai_analyzer::context_preview(&analysis, diff.as_deref())
}

#[tauri::command]
fn get_origin_url(state: State<AppState>, analysis_id: String) -> Result<Option<String>, String> {
    let analysis = db::analysis_by_id(&db::connect(&state.database_path)?, &analysis_id)?;
    Ok(git_analyzer::origin_url(&analysis.repository))
}

#[tauri::command]
fn link_github_origin(
    state: State<AppState>,
    analysis_id: String,
    repository: String,
) -> Result<String, String> {
    let analysis = db::analysis_by_id(&db::connect(&state.database_path)?, &analysis_id)?;
    let token = security::get_secret("github_token")?;
    let remote_url = github_client::resolve_github_repository(&repository, &token)?;
    git_analyzer::link_github_origin(&analysis.repository, &remote_url)?;
    Ok(remote_url)
}

#[tauri::command]
fn remote_branch_exists(state: State<AppState>, analysis_id: String) -> Result<bool, String> {
    let analysis = db::analysis_by_id(&db::connect(&state.database_path)?, &analysis_id)?;
    let token = security::get_secret("github_token")?;
    git_analyzer::remote_branch_exists(&analysis.repository, &token)
}

#[tauri::command]
fn push_current_branch(state: State<AppState>, analysis_id: String) -> Result<(), String> {
    let analysis = db::analysis_by_id(&db::connect(&state.database_path)?, &analysis_id)?;
    let token = security::get_secret("github_token")?;
    git_analyzer::push_current_branch(&analysis.repository, &token)
}

#[tauri::command]
fn create_github_pr(state: State<AppState>, input: CreatePrInput) -> Result<String, String> {
    let connection = db::connect(&state.database_path)?;
    let analysis = db::analysis_by_id(&connection, &input.analysis_id)?;
    let token = security::get_secret("github_token")?;
    let url = github_client::create_pull_request(&analysis, &input, &token)?;
    db::save_pr_url(&connection, &input.analysis_id, &url)?;
    Ok(url)
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Result<AppSettings, String> {
    let mut settings = db::load_settings(&db::connect(&state.database_path)?)?;
    settings.github_token_configured = security::has_secret("github_token");
    settings.ai_key_configured = security::has_secret("openai_api_key");
    Ok(settings)
}

#[tauri::command]
fn save_settings(
    state: State<AppState>,
    mut settings: AppSettings,
    github_token: Option<String>,
    ai_api_key: Option<String>,
) -> Result<AppSettings, String> {
    settings.ai_endpoint = settings.ai_endpoint.trim().to_string();
    settings.ai_model = settings.ai_model.trim().to_string();
    settings.ai_auth_header = settings.ai_auth_header.trim().to_string();
    ai_analyzer::validate_settings(&settings)?;
    if let Some(token) = github_token.filter(|value| !value.trim().is_empty()) {
        security::save_secret("github_token", token.trim())?;
        security::verify_secret("github_token", token.trim())?;
    }
    let supplied_ai_key = ai_api_key.filter(|value| !value.trim().is_empty());
    if let Some(key) = supplied_ai_key.as_ref() {
        security::save_secret("openai_api_key", key.trim())?;
        security::verify_secret("openai_api_key", key.trim())?;
    }
    settings.github_token_configured = security::has_secret("github_token");
    settings.ai_key_configured = security::has_secret("openai_api_key");
    if settings.ai_enabled && settings.ai_auth_scheme != "none" && !settings.ai_key_configured {
        return Err("Add an API key before enabling AI assistance.".into());
    }
    db::save_settings(&db::connect(&state.database_path)?, &settings)?;
    Ok(settings)
}

fn ai_api_key(settings: &AppSettings) -> Result<String, String> {
    if settings.ai_auth_scheme == "none" {
        Ok(String::new())
    } else {
        security::get_secret("openai_api_key")
    }
}

fn truncate(mut value: String, limit: usize) -> String {
    if value.len() > limit {
        value.truncate(limit);
        value.push_str("\n\n[Output truncated by PRPilot]");
    }
    value
}

fn resolve_repository(
    state: &State<AppState>,
    repository_id: &str,
) -> Result<RepositoryInfo, String> {
    if let Some(repository) = state
        .selected_repository
        .lock()
        .map_err(|_| "Repository selection lock failed.")?
        .as_ref()
        .filter(|repository| repository.id == repository_id)
        .cloned()
    {
        return git_analyzer::inspect_repository(
            Path::new(&repository.path),
            Some(&repository.base_branch),
        );
    }
    let connection = db::connect(&state.database_path)?;
    let path = db::repository_path(&connection, repository_id)?.ok_or_else(|| {
        "Repository not found. Select it again to refresh local history.".to_string()
    })?;
    git_analyzer::inspect_repository(Path::new(&path), None)
}

pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        log::error!("unhandled Rust panic: {info}");
    }));
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(5_000_000)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|error| format!("Could not resolve app data folder: {error}"))?;
            std::fs::create_dir_all(&data_dir)?;
            let database_path = data_dir.join("prpilot.db");
            db::connect(&database_path).map_err(std::io::Error::other)?;
            app.manage(AppState {
                database_path,
                running_pid: Mutex::new(None),
                selected_repository: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            select_repo,
            analyze_branch,
            analyze_selected_path,
            get_latest_analysis,
            list_branches,
            get_commit_timeline,
            list_analysis_history,
            get_analysis,
            get_file_diff,
            run_test_command,
            cancel_test_command,
            save_pr_draft,
            generate_pr_draft,
            get_ai_context_preview,
            get_origin_url,
            link_github_origin,
            remote_branch_exists,
            push_current_branch,
            create_github_pr,
            get_settings,
            save_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running PRPilot");
}
