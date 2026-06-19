use crate::cli::Language;
use crate::config::{language as config_language, project_root as config_project_root};
use crate::error::TestsmithError;
use crate::file_ops::FileSystem;
use crate::resolver::StructureResolver;
use crate::resolver::go_test::GoResolver;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestStatus {
    Passed,
    Failed,
}

impl TestStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TestStatus::Passed => "PASSED",
            TestStatus::Failed => "FAILED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRunResult {
    pub status: TestStatus,
    pub command: String,
    pub output: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TestCommand {
    program: String,
    args: Vec<String>,
    cwd: PathBuf,
}

impl TestCommand {
    fn display(&self) -> String {
        let mut parts = vec![self.program.clone()];
        parts.extend(self.args.clone());
        parts.join(" ")
    }
}

pub fn run_tests_for_file(path: &Path) -> Result<TestRunResult, TestsmithError> {
    let language = config_language::detect_language(path)?;
    let command = match language {
        Language::Rust => build_rust_command(path)?,
        Language::Go => build_go_command(path)?,
        _ => {
            return Err(TestsmithError::InvalidSourceFile {
                reason: "Test running is currently supported only for Rust and Go".to_string(),
            });
        }
    };

    let output = Command::new(&command.program)
        .args(&command.args)
        .current_dir(&command.cwd)
        .output()
        .map_err(|e| TestsmithError::IoError { source: e })?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = if stderr.is_empty() {
        stdout.to_string()
    } else if stdout.is_empty() {
        stderr.to_string()
    } else {
        format!("{stdout}\n{stderr}")
    };

    let status = parse_test_status(language, output.status.success(), &combined);

    Ok(TestRunResult {
        status,
        command: command.display(),
        output: combined,
    })
}

fn build_rust_command(path: &Path) -> Result<TestCommand, TestsmithError> {
    let root = config_project_root::find_project_root(path, Language::Rust).ok_or_else(|| {
        TestsmithError::ConfigError {
            reason: "Could not find Cargo.toml for Rust test run".to_string(),
        }
    })?;
    let canonical_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let relative_path =
        canonical_path
            .strip_prefix(&root)
            .map_err(|_| TestsmithError::InvalidPath {
                path: path.to_path_buf(),
                reason: "Rust file is outside the Cargo project root".to_string(),
            })?;

    let mut args = vec!["test".to_string()];

    if is_integration_test(relative_path) {
        if let Some(stem) = relative_path.file_stem().and_then(|stem| stem.to_str()) {
            args.push("--test".to_string());
            args.push(stem.to_string());
        }
    } else if let Some(filter) = rust_module_filter(relative_path) {
        args.push(filter);
    }

    Ok(TestCommand {
        program: "cargo".to_string(),
        args,
        cwd: root,
    })
}

fn build_go_command(path: &Path) -> Result<TestCommand, TestsmithError> {
    let test_path = resolve_go_test_path(path)?;

    let root =
        config_project_root::find_project_root(&test_path, Language::Go).ok_or_else(|| {
            TestsmithError::ConfigError {
                reason: "Could not find go.mod for Go test run".to_string(),
            }
        })?;
    let canonical_path = test_path
        .canonicalize()
        .unwrap_or_else(|_| test_path.to_path_buf());
    let parent = canonical_path
        .parent()
        .ok_or_else(|| TestsmithError::InvalidPath {
            path: test_path.clone(),
            reason: "Go test file has no parent directory".to_string(),
        })?;

    let package = go_package_arg(&root, parent)?;
    let mut args = vec!["test".to_string(), package];

    let content =
        std::fs::read_to_string(&test_path).map_err(|e| TestsmithError::FileReadError {
            path: test_path.clone(),
            source: e,
        })?;
    let tests = collect_go_test_names(&content);
    if !tests.is_empty() {
        args.push("-run".to_string());
        args.push(format!("^({})$", tests.join("|")));
    }

    Ok(TestCommand {
        program: "go".to_string(),
        args,
        cwd: root,
    })
}

fn resolve_go_test_path(path: &Path) -> Result<PathBuf, TestsmithError> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if file_name.ends_with("_test.go") {
        return Ok(path.to_path_buf());
    }

    let fs = FileSystem::new_os();
    GoResolver::new().resolve_test_path(&fs, path, Language::Go)
}

fn is_integration_test(relative_path: &Path) -> bool {
    relative_path
        .components()
        .next()
        .and_then(|component| component.as_os_str().to_str())
        == Some("tests")
        && relative_path.components().count() == 2
}

fn rust_module_filter(relative_path: &Path) -> Option<String> {
    let mut components: Vec<String> = relative_path
        .components()
        .filter_map(|component| component.as_os_str().to_str().map(|part| part.to_string()))
        .collect();

    if components.first().map(|part| part.as_str()) != Some("src") {
        return None;
    }

    components.remove(0);
    if components.is_empty() {
        return None;
    }

    let last = components.pop()?;
    let stem = last.strip_suffix(".rs").unwrap_or(&last);
    if stem != "lib" && stem != "main" && stem != "mod" {
        components.push(stem.to_string());
    }

    if components.is_empty() {
        None
    } else {
        Some(components.join("::"))
    }
}

fn go_package_arg(root: &Path, package_dir: &Path) -> Result<String, TestsmithError> {
    let relative = package_dir
        .strip_prefix(root)
        .map_err(|_| TestsmithError::InvalidPath {
            path: package_dir.to_path_buf(),
            reason: "Go test file is outside the Go module root".to_string(),
        })?;

    if relative.as_os_str().is_empty() {
        return Ok(".".to_string());
    }

    let parts: Vec<&str> = relative
        .components()
        .filter_map(|component| component.as_os_str().to_str())
        .collect();

    Ok(format!("./{}", parts.join("/")))
}

fn collect_go_test_names(content: &str) -> Vec<String> {
    let test_regex = Regex::new(r"(?m)^\s*func\s+(Test[A-Za-z0-9_]*)\s*\(").unwrap();
    test_regex
        .captures_iter(content)
        .filter_map(|captures| captures.get(1).map(|name| name.as_str().to_string()))
        .collect()
}

fn parse_test_status(language: Language, command_success: bool, output: &str) -> TestStatus {
    match language {
        Language::Rust => parse_rust_status(command_success, output),
        Language::Go => parse_go_status(command_success, output),
        _ => {
            if command_success {
                TestStatus::Passed
            } else {
                TestStatus::Failed
            }
        }
    }
}

fn parse_rust_status(command_success: bool, output: &str) -> TestStatus {
    if output.contains("test result: FAILED") {
        return TestStatus::Failed;
    }

    if output.contains("test result: ok") {
        return TestStatus::Passed;
    }

    if command_success {
        TestStatus::Passed
    } else {
        TestStatus::Failed
    }
}

fn parse_go_status(command_success: bool, output: &str) -> TestStatus {
    if output
        .lines()
        .any(|line| line.starts_with("FAIL") || line.starts_with("--- FAIL:"))
    {
        return TestStatus::Failed;
    }

    if output.lines().any(|line| line.starts_with("ok ")) {
        return TestStatus::Passed;
    }

    if command_success {
        TestStatus::Passed
    } else {
        TestStatus::Failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_collect_go_test_names() {
        let content = r#"
func TestOne(t *testing.T) {}
func helper() {}
func TestTwo(t *testing.T) {}
"#;

        assert_eq!(collect_go_test_names(content), vec!["TestOne", "TestTwo"]);
    }

    #[test]
    fn test_parse_rust_passed() {
        let output = "test result: ok. 1 passed; 0 failed;";
        assert_eq!(
            parse_test_status(Language::Rust, true, output),
            TestStatus::Passed
        );
    }

    #[test]
    fn test_parse_rust_failed() {
        let output = "test result: FAILED. 0 passed; 1 failed;";
        assert_eq!(
            parse_test_status(Language::Rust, false, output),
            TestStatus::Failed
        );
    }

    #[test]
    fn test_parse_go_passed() {
        let output = "ok  \texample.com/project/pkg\t0.123s";
        assert_eq!(
            parse_test_status(Language::Go, true, output),
            TestStatus::Passed
        );
    }

    #[test]
    fn test_parse_go_failed() {
        let output = "--- FAIL: TestOne (0.00s)\nFAIL";
        assert_eq!(
            parse_test_status(Language::Go, false, output),
            TestStatus::Failed
        );
    }

    #[test]
    fn test_rust_module_filter() {
        assert_eq!(
            rust_module_filter(Path::new("src/resolver/go_test.rs")),
            Some("resolver::go_test".to_string())
        );
        assert_eq!(rust_module_filter(Path::new("src/lib.rs")), None);
        assert_eq!(
            rust_module_filter(Path::new("src/resolver/mod.rs")),
            Some("resolver".to_string())
        );
    }

    #[test]
    fn test_integration_test_detection() {
        assert!(is_integration_test(Path::new("tests/cli.rs")));
        assert!(!is_integration_test(Path::new("tests/fixtures/helper.rs")));
        assert!(!is_integration_test(Path::new("src/lib.rs")));
    }

    #[test]
    fn test_build_go_command_resolves_source_file_to_test_file() {
        let temp_dir = TempDir::new().unwrap();
        let package_dir = temp_dir.path().join("pkg");
        fs::create_dir_all(&package_dir).unwrap();
        fs::write(
            temp_dir.path().join("go.mod"),
            "module example.com/project\n",
        )
        .unwrap();
        fs::write(package_dir.join("foo.go"), "package pkg\n").unwrap();
        fs::write(
            package_dir.join("foo_test.go"),
            "package pkg\n\nfunc TestFoo(t *testing.T) {}\n",
        )
        .unwrap();

        let command = build_go_command(&package_dir.join("foo.go")).unwrap();
        assert_eq!(command.program, "go");
        assert_eq!(
            command.args,
            vec![
                "test".to_string(),
                "./pkg".to_string(),
                "-run".to_string(),
                "^(TestFoo)$".to_string()
            ]
        );
        assert_eq!(
            command.cwd.canonicalize().unwrap(),
            temp_dir.path().canonicalize().unwrap()
        );
    }
}
