use crate::types::TestCommand;
use serde_json::Value;
use std::{fs, path::Path};

pub fn detect(repo_path: &str) -> Vec<TestCommand> {
    let root = Path::new(repo_path);
    let package_path = root.join("package.json");
    if !package_path.exists() {
        return vec![];
    }
    let Ok(contents) = fs::read_to_string(package_path) else {
        return vec![];
    };
    let Ok(package): Result<Value, _> = serde_json::from_str(&contents) else {
        return vec![];
    };
    let Some(scripts) = package.get("scripts").and_then(Value::as_object) else {
        return vec![];
    };
    let manager = if root.join("pnpm-lock.yaml").exists() {
        "pnpm"
    } else if root.join("yarn.lock").exists() {
        "yarn"
    } else {
        "npm"
    };
    let preferred = [
        "lint",
        "typecheck",
        "check",
        "test",
        "test:unit",
        "test:coverage",
        "build",
    ];
    preferred
        .iter()
        .filter(|name| scripts.contains_key(**name))
        .map(|name| TestCommand {
            command: if manager == "npm" {
                format!("npm run {name}")
            } else {
                format!("{manager} {name}")
            },
            label: label(name),
            source: "package.json".into(),
        })
        .collect()
}

fn label(name: &str) -> String {
    match name {
        "lint" => "Static lint checks",
        "typecheck" => "TypeScript type checking",
        "check" => "Repository checks",
        "test" => "Test suite",
        "test:unit" => "Unit tests",
        "test:coverage" => "Test coverage",
        "build" => "Production build",
        _ => name,
    }
    .into()
}
