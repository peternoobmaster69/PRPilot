use crate::{
    git_analyzer,
    types::{ChangedFile, ChangedSymbol, RepositoryInfo},
};
use regex::Regex;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
use tree_sitter::{Language, Node, Parser};

const MAX_SOURCE_BYTES: u64 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LineRange {
    start: usize,
    end: usize,
}

pub fn analyze(
    repository: &RepositoryInfo,
    files: &[ChangedFile],
) -> Result<Vec<ChangedSymbol>, String> {
    let root = Path::new(&repository.path)
        .canonicalize()
        .map_err(|error| format!("Could not resolve repository path for parsing: {error}"))?;
    let mut symbols = Vec::new();
    for file in files {
        if file.status == "deleted" || !supports_extension(&file.extension) {
            continue;
        }
        let path = safe_source_path(&root, &file.path)?;
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_file() || metadata.len() > MAX_SOURCE_BYTES {
            continue;
        }
        let source = fs::read_to_string(&path)
            .map_err(|error| format!("Could not read {} for parsing: {error}", file.path))?;
        let ranges = changed_line_ranges(repository, &file.path)?;
        if ranges.is_empty() {
            continue;
        }
        symbols.extend(parse_changed_symbols(
            &file.path,
            &file.extension,
            &source,
            &ranges,
        )?);
    }
    symbols.sort_by(|left, right| {
        left.file_path
            .cmp(&right.file_path)
            .then(left.start_line.cmp(&right.start_line))
            .then(left.kind.cmp(&right.kind))
    });
    Ok(symbols)
}

fn parse_changed_symbols(
    file_path: &str,
    extension: &str,
    source: &str,
    ranges: &[LineRange],
) -> Result<Vec<ChangedSymbol>, String> {
    let mut parser = Parser::new();
    let language = language_for(extension)
        .ok_or_else(|| format!("No parser is configured for .{extension} files."))?;
    parser
        .set_language(&language)
        .map_err(|error| format!("Could not load the .{extension} parser: {error}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| format!("Tree-sitter could not parse {file_path}."))?;
    let mut symbols = Vec::new();
    visit(
        tree.root_node(),
        source.as_bytes(),
        file_path,
        ranges,
        &mut symbols,
    );
    let mut seen = HashSet::new();
    symbols.retain(|symbol| {
        seen.insert((
            symbol.file_path.clone(),
            symbol.name.clone(),
            symbol.kind.clone(),
            symbol.start_line,
        ))
    });
    Ok(symbols)
}

fn visit(
    node: Node<'_>,
    source: &[u8],
    file_path: &str,
    ranges: &[LineRange],
    symbols: &mut Vec<ChangedSymbol>,
) {
    if overlaps_changes(node, ranges) {
        if let Some((name, kind)) = declaration(node, source) {
            symbols.push(symbol(node, file_path, name, kind, is_exported(node)));
        } else if node.kind() == "call_expression" {
            if let Some((name, kind)) = call_symbol(node, source) {
                symbols.push(symbol(node, file_path, name, kind, false));
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        visit(child, source, file_path, ranges, symbols);
    }
}

fn declaration(node: Node<'_>, source: &[u8]) -> Option<(String, String)> {
    let kind = match node.kind() {
        "function_declaration" | "generator_function_declaration" => "function",
        "class_declaration" | "abstract_class_declaration" => "class",
        "method_definition" | "method_signature" => "method",
        "interface_declaration" => "interface",
        "type_alias_declaration" => "type",
        "enum_declaration" => "enum",
        "variable_declarator" => {
            let value = node.child_by_field_name("value")?;
            if matches!(
                value.kind(),
                "arrow_function" | "function_expression" | "generator_function"
            ) {
                "function"
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let name = node.child_by_field_name("name")?;
    Some((node_text(name, source)?, kind.into()))
}

fn call_symbol(node: Node<'_>, source: &[u8]) -> Option<(String, String)> {
    let function = node.child_by_field_name("function")?;
    let callee = node_text(function, source)?.replace(' ', "");
    let arguments = node.child_by_field_name("arguments")?;
    let first_argument = arguments
        .named_child(0)
        .and_then(|child| node_text(child, source));

    if let Some(method) = ["get", "post", "put", "patch", "delete", "options", "head"]
        .iter()
        .find(|method| callee.ends_with(&format!(".{method}")))
    {
        let route = first_argument
            .map(|value| trim_string_literal(&value))
            .unwrap_or_else(|| "(dynamic route)".into());
        return Some((format!("{} {route}", method.to_uppercase()), "route".into()));
    }

    let test_kind = if callee == "describe" || callee.starts_with("describe.") {
        Some("suite")
    } else if ["it", "test"].iter().any(|name| {
        callee == *name
            || callee.starts_with(&format!("{name}."))
            || callee.ends_with(&format!(".{name}"))
    }) {
        Some("test")
    } else {
        None
    }?;
    let name = first_argument
        .map(|value| trim_string_literal(&value))
        .unwrap_or_else(|| "(dynamic test name)".into());
    Some((name, test_kind.into()))
}

fn symbol(
    node: Node<'_>,
    file_path: &str,
    name: String,
    kind: String,
    exported: bool,
) -> ChangedSymbol {
    ChangedSymbol {
        file_path: file_path.into(),
        name,
        kind,
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        exported,
    }
}

fn is_exported(mut node: Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        if parent.kind() == "export_statement" {
            return true;
        }
        if matches!(parent.kind(), "program" | "statement_block" | "class_body") {
            return false;
        }
        node = parent;
    }
    false
}

fn overlaps_changes(node: Node<'_>, ranges: &[LineRange]) -> bool {
    let start = node.start_position().row + 1;
    let end = node.end_position().row + 1;
    ranges
        .iter()
        .any(|range| start <= range.end && end >= range.start)
}

fn changed_line_ranges(
    repository: &RepositoryInfo,
    file_path: &str,
) -> Result<Vec<LineRange>, String> {
    let range = format!("{}...HEAD", repository.base_branch);
    let output = git_analyzer::git(
        Path::new(&repository.path),
        &[
            "diff",
            "--unified=0",
            "--no-ext-diff",
            &range,
            "--",
            file_path,
        ],
    )?;
    parse_hunk_ranges(&output)
}

fn parse_hunk_ranges(diff: &str) -> Result<Vec<LineRange>, String> {
    let header = Regex::new(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")
        .map_err(|error| format!("Could not compile diff-range parser: {error}"))?;
    Ok(diff
        .lines()
        .filter_map(|line| header.captures(line))
        .filter_map(|captures| {
            let start = captures.get(1)?.as_str().parse::<usize>().ok()?;
            let count = captures
                .get(2)
                .and_then(|value| value.as_str().parse::<usize>().ok())
                .unwrap_or(1);
            (count > 0).then_some(LineRange {
                start,
                end: start + count.saturating_sub(1),
            })
        })
        .collect())
}

fn language_for(extension: &str) -> Option<Language> {
    match extension {
        "ts" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        "tsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        "js" | "jsx" | "mjs" | "cjs" => Some(tree_sitter_javascript::LANGUAGE.into()),
        _ => None,
    }
}

fn supports_extension(extension: &str) -> bool {
    matches!(extension, "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs")
}

fn safe_source_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let candidate = root.join(relative);
    let canonical = candidate
        .canonicalize()
        .map_err(|error| format!("Could not resolve changed file {relative}: {error}"))?;
    if !canonical.starts_with(root) {
        return Err(format!(
            "Refusing to parse a changed file outside the repository: {relative}"
        ));
    }
    Ok(canonical)
}

fn node_text(node: Node<'_>, source: &[u8]) -> Option<String> {
    node.utf8_text(source).ok().map(str::to_string)
}

fn trim_string_literal(value: &str) -> String {
    value
        .trim()
        .trim_matches(|character| matches!(character, '"' | '\'' | '`'))
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_only_symbols_overlapping_changed_lines() {
        let source = r#"
export function unchanged() {
  return 1;
}

export function changed() {
  return 2;
}
"#;
        let symbols = parse_changed_symbols(
            "src/example.ts",
            "ts",
            source,
            &[LineRange { start: 7, end: 7 }],
        )
        .unwrap();
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].name, "changed");
        assert!(symbols[0].exported);
    }

    #[test]
    fn extracts_routes_tests_and_tsx_functions() {
        let source = r#"
export const Account = () => <main>Account</main>;
router.post("/accounts", createAccount);
describe("accounts", () => {
  it("creates an account", () => {});
});
"#;
        let symbols = parse_changed_symbols(
            "src/account.tsx",
            "tsx",
            source,
            &[LineRange { start: 1, end: 6 }],
        )
        .unwrap();
        assert!(symbols
            .iter()
            .any(|symbol| symbol.name == "Account" && symbol.kind == "function"));
        assert!(symbols
            .iter()
            .any(|symbol| symbol.name == "POST /accounts" && symbol.kind == "route"));
        assert!(symbols
            .iter()
            .any(|symbol| symbol.name == "creates an account" && symbol.kind == "test"));
    }

    #[test]
    fn parses_zero_context_hunk_ranges() {
        let ranges =
            parse_hunk_ranges("@@ -1,0 +2,3 @@\n+one\n+two\n+three\n@@ -9 +12 @@\n-old\n+new")
                .unwrap();
        assert_eq!(
            ranges,
            vec![
                LineRange { start: 2, end: 4 },
                LineRange { start: 12, end: 12 }
            ]
        );
    }
}
