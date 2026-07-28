use crate::types::{
    AnalysisHistoryItem, AnalysisResult, AppSettings, PullRequestDraft, TestRunResult,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub fn connect(path: &Path) -> Result<Connection, String> {
    let connection = Connection::open(path)
        .map_err(|error| format!("Could not open local database: {error}"))?;
    connection
        .execute_batch(
            r#"
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            CREATE TABLE IF NOT EXISTS repositories (
              id TEXT PRIMARY KEY,
              path TEXT NOT NULL UNIQUE,
              name TEXT NOT NULL,
              provider TEXT,
              remote_url TEXT,
              default_branch TEXT,
              created_at TEXT NOT NULL,
              updated_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS analysis_runs (
              id TEXT PRIMARY KEY,
              repository_id TEXT NOT NULL,
              branch_name TEXT NOT NULL,
              base_branch TEXT NOT NULL,
              status TEXT NOT NULL,
              risk_score INTEGER,
              test_score INTEGER,
              verdict TEXT,
              payload TEXT NOT NULL,
              created_at TEXT NOT NULL,
              FOREIGN KEY (repository_id) REFERENCES repositories(id)
            );
            CREATE TABLE IF NOT EXISTS changed_files (
              id TEXT PRIMARY KEY,
              analysis_run_id TEXT NOT NULL,
              path TEXT NOT NULL,
              status TEXT NOT NULL,
              additions INTEGER NOT NULL,
              deletions INTEGER NOT NULL,
              category TEXT,
              risk_signals TEXT,
              FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS changed_symbols (
              id TEXT PRIMARY KEY,
              analysis_run_id TEXT NOT NULL,
              file_path TEXT NOT NULL,
              name TEXT NOT NULL,
              kind TEXT NOT NULL,
              start_line INTEGER NOT NULL,
              end_line INTEGER NOT NULL,
              exported INTEGER NOT NULL,
              FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS findings (
              id TEXT PRIMARY KEY,
              analysis_run_id TEXT NOT NULL,
              rule_id TEXT,
              title TEXT NOT NULL,
              category TEXT NOT NULL,
              severity TEXT NOT NULL,
              message TEXT NOT NULL,
              evidence TEXT,
              recommendation TEXT,
              file_path TEXT,
              line_number INTEGER,
              FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS test_runs (
              id TEXT PRIMARY KEY,
              analysis_run_id TEXT NOT NULL,
              command TEXT NOT NULL,
              status TEXT NOT NULL,
              exit_code INTEGER,
              duration_ms INTEGER,
              stdout TEXT,
              stderr TEXT,
              created_at TEXT NOT NULL,
              FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS pr_drafts (
              id TEXT PRIMARY KEY,
              analysis_run_id TEXT NOT NULL UNIQUE,
              title TEXT NOT NULL,
              body TEXT NOT NULL,
              provider TEXT,
              external_pr_url TEXT,
              created_at TEXT NOT NULL,
              updated_at TEXT NOT NULL,
              FOREIGN KEY (analysis_run_id) REFERENCES analysis_runs(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS app_settings (
              key TEXT PRIMARY KEY,
              value TEXT NOT NULL,
              updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_analysis_runs_repository_branch_created
              ON analysis_runs(repository_id, branch_name, created_at DESC);
            "#,
        )
        .map_err(|error| format!("Could not initialize local database: {error}"))?;
    Ok(connection)
}

pub fn save_analysis(connection: &mut Connection, analysis: &AnalysisResult) -> Result<(), String> {
    let transaction = connection.transaction().map_err(db_error)?;
    let now = &analysis.created_at;
    let repo = &analysis.repository;
    transaction
        .execute(
            r#"INSERT INTO repositories (id,path,name,provider,remote_url,default_branch,created_at,updated_at)
               VALUES (?1,?2,?3,'github',?4,?5,?6,?6)
               ON CONFLICT(id) DO UPDATE SET path=excluded.path,name=excluded.name,remote_url=excluded.remote_url,
                 default_branch=excluded.default_branch,updated_at=excluded.updated_at"#,
            params![repo.id, repo.path, repo.name, repo.remote_url, repo.base_branch, now],
        )
        .map_err(db_error)?;
    transaction
        .execute(
            r#"INSERT INTO analysis_runs
               (id,repository_id,branch_name,base_branch,status,risk_score,test_score,verdict,payload,created_at)
               VALUES (?1,?2,?3,?4,'complete',?5,100,?6,?7,?8)"#,
            params![
                analysis.id,
                repo.id,
                repo.current_branch,
                repo.base_branch,
                analysis.readiness_score,
                analysis.verdict,
                serde_json::to_string(analysis).map_err(json_error)?,
                now
            ],
        )
        .map_err(db_error)?;
    for file in &analysis.changed_files {
        transaction
            .execute(
                r#"INSERT INTO changed_files
                   (id,analysis_run_id,path,status,additions,deletions,category,risk_signals)
                   VALUES (?1,?2,?3,?4,?5,?6,?7,?8)"#,
                params![
                    uuid::Uuid::new_v4().to_string(),
                    analysis.id,
                    file.path,
                    file.status,
                    file.additions,
                    file.deletions,
                    file.category,
                    serde_json::to_string(&file.risk_signals).map_err(json_error)?
                ],
            )
            .map_err(db_error)?;
    }
    for symbol in &analysis.changed_symbols {
        transaction
            .execute(
                r#"INSERT INTO changed_symbols
                   (id,analysis_run_id,file_path,name,kind,start_line,end_line,exported)
                   VALUES (?1,?2,?3,?4,?5,?6,?7,?8)"#,
                params![
                    uuid::Uuid::new_v4().to_string(),
                    analysis.id,
                    symbol.file_path,
                    symbol.name,
                    symbol.kind,
                    symbol.start_line as i64,
                    symbol.end_line as i64,
                    symbol.exported
                ],
            )
            .map_err(db_error)?;
    }
    for finding in &analysis.findings {
        transaction
            .execute(
                r#"INSERT INTO findings
                   (id,analysis_run_id,rule_id,title,category,severity,message,evidence,recommendation,file_path)
                   VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)"#,
                params![
                    finding.id,
                    analysis.id,
                    finding.rule_id,
                    finding.title,
                    finding.category,
                    finding.severity,
                    finding.message,
                    finding.evidence,
                    finding.recommendation,
                    finding.file_path
                ],
            )
            .map_err(db_error)?;
    }
    transaction
        .execute(
            r#"INSERT INTO pr_drafts (id,analysis_run_id,title,body,provider,created_at,updated_at)
               VALUES (?1,?2,?3,?4,'github',?5,?5)"#,
            params![
                analysis.draft.id,
                analysis.id,
                analysis.draft.title,
                analysis.draft.body,
                now
            ],
        )
        .map_err(db_error)?;
    transaction.commit().map_err(db_error)
}

pub fn latest_analysis(connection: &Connection) -> Result<Option<AnalysisResult>, String> {
    let payload: Option<String> = connection
        .query_row(
            "SELECT payload FROM analysis_runs ORDER BY created_at DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    payload
        .map(|value| serde_json::from_str(&value).map_err(json_error))
        .transpose()
}

pub fn analysis_by_id(connection: &Connection, id: &str) -> Result<AnalysisResult, String> {
    let payload: String = connection
        .query_row(
            "SELECT payload FROM analysis_runs WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .map_err(|_| "Analysis not found. Run the branch analysis again.".to_string())?;
    serde_json::from_str(&payload).map_err(json_error)
}

pub fn repository_path(connection: &Connection, id: &str) -> Result<Option<String>, String> {
    connection
        .query_row("SELECT path FROM repositories WHERE id=?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(db_error)
}

pub fn analysis_history(
    connection: &Connection,
    repository_id: &str,
    branch_name: Option<&str>,
) -> Result<Vec<AnalysisHistoryItem>, String> {
    let mut analyses = Vec::new();
    if let Some(branch) = branch_name {
        let mut statement = connection
            .prepare(
                "SELECT payload FROM analysis_runs
                 WHERE repository_id=?1 AND branch_name=?2
                 ORDER BY created_at DESC LIMIT 200",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map(params![repository_id, branch], |row| {
                row.get::<_, String>(0)
            })
            .map_err(db_error)?;
        for row in rows {
            analyses.push(history_item(&row.map_err(db_error)?)?);
        }
    } else {
        let mut statement = connection
            .prepare(
                "SELECT payload FROM analysis_runs
                 WHERE repository_id=?1
                 ORDER BY created_at DESC LIMIT 200",
            )
            .map_err(db_error)?;
        let rows = statement
            .query_map([repository_id], |row| row.get::<_, String>(0))
            .map_err(db_error)?;
        for row in rows {
            analyses.push(history_item(&row.map_err(db_error)?)?);
        }
    }
    Ok(analyses)
}

pub fn update_analysis(connection: &Connection, analysis: &AnalysisResult) -> Result<(), String> {
    connection
        .execute(
            "UPDATE analysis_runs SET payload=?1,risk_score=?2,verdict=?3 WHERE id=?4",
            params![
                serde_json::to_string(analysis).map_err(json_error)?,
                analysis.readiness_score,
                analysis.verdict,
                analysis.id
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn add_test_run(
    connection: &Connection,
    analysis: &mut AnalysisResult,
    run: &TestRunResult,
) -> Result<(), String> {
    connection
        .execute(
            r#"INSERT INTO test_runs (id,analysis_run_id,command,status,exit_code,duration_ms,stdout,stderr,created_at)
               VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)"#,
            params![run.id, analysis.id, run.command, run.status, run.exit_code, run.duration_ms, run.stdout, run.stderr, run.created_at],
        )
        .map_err(db_error)?;
    analysis.test_runs.insert(0, run.clone());
    update_analysis(connection, analysis)
}

pub fn save_draft(
    connection: &Connection,
    analysis: &mut AnalysisResult,
    title: String,
    body: String,
) -> Result<PullRequestDraft, String> {
    let updated_at = chrono::Utc::now().to_rfc3339();
    let draft = PullRequestDraft {
        id: analysis.draft.id.clone(),
        title,
        body,
        updated_at,
    };
    connection
        .execute(
            "UPDATE pr_drafts SET title=?1,body=?2,updated_at=?3 WHERE analysis_run_id=?4",
            params![draft.title, draft.body, draft.updated_at, analysis.id],
        )
        .map_err(db_error)?;
    analysis.draft = draft.clone();
    update_analysis(connection, analysis)?;
    Ok(draft)
}

pub fn load_settings(connection: &Connection) -> Result<AppSettings, String> {
    let value: Option<String> = connection
        .query_row(
            "SELECT value FROM app_settings WHERE key='settings'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(db_error)?;
    value
        .map(|json| serde_json::from_str(&json).map_err(json_error))
        .transpose()
        .map(|value| value.unwrap_or_default())
}

pub fn save_settings(connection: &Connection, settings: &AppSettings) -> Result<(), String> {
    connection
        .execute(
            r#"INSERT INTO app_settings (key,value,updated_at) VALUES ('settings',?1,?2)
               ON CONFLICT(key) DO UPDATE SET value=excluded.value,updated_at=excluded.updated_at"#,
            params![
                serde_json::to_string(settings).map_err(json_error)?,
                chrono::Utc::now().to_rfc3339()
            ],
        )
        .map_err(db_error)?;
    Ok(())
}

pub fn save_pr_url(connection: &Connection, analysis_id: &str, url: &str) -> Result<(), String> {
    connection
        .execute(
            "UPDATE pr_drafts SET external_pr_url=?1,updated_at=?2 WHERE analysis_run_id=?3",
            params![url, chrono::Utc::now().to_rfc3339(), analysis_id],
        )
        .map_err(db_error)?;
    Ok(())
}

fn db_error(error: rusqlite::Error) -> String {
    format!("Local database error: {error}")
}

fn json_error(error: serde_json::Error) -> String {
    format!("Could not serialize local analysis: {error}")
}

fn history_item(payload: &str) -> Result<AnalysisHistoryItem, String> {
    let analysis: AnalysisResult = serde_json::from_str(payload).map_err(json_error)?;
    Ok(AnalysisHistoryItem {
        id: analysis.id,
        branch_name: analysis.repository.current_branch,
        base_branch: analysis.repository.base_branch,
        created_at: analysis.created_at,
        verdict: analysis.verdict,
        readiness_score: analysis.readiness_score,
        changed_file_count: analysis.changed_files.len(),
        changed_symbol_count: analysis.changed_symbols.len(),
        finding_count: analysis.findings.len(),
        passed_test_count: analysis
            .test_runs
            .iter()
            .filter(|run| run.status == "passed")
            .count(),
        failed_test_count: analysis
            .test_runs
            .iter()
            .filter(|run| run.status != "passed")
            .count(),
    })
}
