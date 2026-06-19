use crate::cli::{Framework, Language};
use crate::config::{
    framework as config_framework, framework_detector, language as config_language,
};
use crate::error::TestsmithError;
use crate::file_ops::FileSystem;
use regex::Regex;
use std::collections::HashSet;
use std::path::Path;

pub fn generate_new_test_snippet(
    fs: &FileSystem,
    current_file: &Path,
) -> Result<String, TestsmithError> {
    let language = config_language::detect_language(current_file)?;
    let framework = framework_detector::detect_framework(current_file, language)?
        .unwrap_or_else(|| config_language::default_framework_for_language(language));

    config_framework::validate_combination(language, framework)?;

    let content = fs.read_file(current_file)?;

    if !is_supported_test_context(current_file, language) && language != Language::Rust {
        return Err(TestsmithError::InvalidSourceFile {
            reason: "Current file is not a recognized test file".to_string(),
        });
    }

    let snippet = match (language, framework) {
        (Language::Java, Framework::JUnit) => generate_java_snippet(&content, true),
        (Language::Java, Framework::JUnit4) => generate_java_snippet(&content, false),
        (Language::Java, Framework::TestNG) => generate_java_snippet(&content, false),
        (Language::Rust, Framework::Native) => generate_rust_snippet(&content),
        (Language::Go, Framework::GoTest) => generate_go_snippet(&content),
        (Language::Python, Framework::Pytest) => generate_python_snippet(&content),
        (Language::JavaScript, Framework::Jest) => generate_js_ts_snippet(&content),
        (Language::TypeScript, Framework::Jest) => generate_js_ts_snippet(&content),
        (Language::TypeScript, Framework::Vitest) => generate_js_ts_snippet(&content),
        _ => {
            return Err(TestsmithError::InvalidCombination {
                language: format!("{:?}", language),
                framework: format!("{:?}", framework),
            });
        }
    };

    Ok(snippet)
}

fn is_supported_test_context(path: &Path, language: Language) -> bool {
    let file_name = match path.file_name().and_then(|n| n.to_str()) {
        Some(name) => name,
        None => return false,
    };

    match language {
        Language::Java => file_name.ends_with("Test.java"),
        Language::Rust => true,
        Language::Go => file_name.ends_with("_test.go"),
        Language::Python => file_name.starts_with("test_") || file_name.ends_with("_test.py"),
        Language::JavaScript => {
            file_name.ends_with(".test.js")
                || file_name.ends_with(".spec.js")
                || file_name.ends_with(".test.jsx")
                || file_name.ends_with(".spec.jsx")
        }
        Language::TypeScript => {
            file_name.ends_with(".test.ts")
                || file_name.ends_with(".spec.ts")
                || file_name.ends_with(".test.tsx")
                || file_name.ends_with(".spec.tsx")
        }
    }
}

fn next_name(existing: &HashSet<String>, base: &str, suffix: &str) -> String {
    if !existing.contains(base) {
        return base.to_string();
    }

    let mut index = 2;
    loop {
        let candidate = format!("{base}{suffix}{index}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn collect_java_names(content: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    let method_regex = Regex::new(
        r"^\s*(?:public\s+)?(?:static\s+)?(?:final\s+)?void\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(\)\s*\{",
    )
    .unwrap();
    let lines: Vec<&str> = content.lines().collect();

    for i in 0..lines.len().saturating_sub(1) {
        if lines[i].trim_start().starts_with("@Test") {
            if let Some(caps) = method_regex.captures(lines[i + 1]) {
                if let Some(name) = caps.get(1) {
                    names.insert(name.as_str().to_string());
                }
            }
        }
    }

    names
}

fn generate_java_snippet(content: &str, junit5: bool) -> String {
    let method_regex = Regex::new(r"^(?P<indent>\s*)(?:(?P<visibility>public)\s+)?(?:static\s+)?(?:final\s+)?void\s+(?P<name>[A-Za-z_][A-Za-z0-9_]*)\s*\(\)\s*\{")
        .unwrap();
    let lines: Vec<&str> = content.lines().collect();
    let mut indent = "    ".to_string();
    let mut visibility = if junit5 {
        String::new()
    } else {
        "public ".to_string()
    };
    let mut base_name = if junit5 {
        "testExample".to_string()
    } else {
        "testExample".to_string()
    };

    for i in 0..lines.len().saturating_sub(1) {
        if lines[i].trim_start().starts_with("@Test") {
            if let Some(caps) = method_regex.captures(lines[i + 1]) {
                if let Some(m) = caps.name("indent") {
                    indent = m.as_str().to_string();
                }
                if let Some(v) = caps.name("visibility") {
                    visibility = format!("{} ", v.as_str());
                } else if junit5 {
                    visibility.clear();
                }
                if let Some(name) = caps.name("name") {
                    base_name = name.as_str().to_string();
                }
                break;
            }
        }
    }

    let existing_names = collect_java_names(content);
    let new_name = if junit5 {
        next_name(&existing_names, &base_name, "")
    } else {
        next_name(&existing_names, &base_name, "")
    };

    format!(
        "{indent}@Test\n{indent}{visibility}void {new_name}() {{\n{indent}    // TODO: Implement test\n{indent}}}\n"
    )
}

fn collect_rust_names(content: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    let fn_regex = Regex::new(r"^\s*fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(\)\s*\{").unwrap();
    let lines: Vec<&str> = content.lines().collect();

    for i in 0..lines.len().saturating_sub(1) {
        if lines[i].trim_start().starts_with("#[test]") {
            if let Some(caps) = fn_regex.captures(lines[i + 1]) {
                if let Some(name) = caps.get(1) {
                    names.insert(name.as_str().to_string());
                }
            }
        }
    }

    names
}

fn collect_go_names(content: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    let fn_regex =
        Regex::new(r"^\s*func\s+(Test[A-Za-z0-9_]*)\s*\(\s*t\s+\*testing\.T\s*\)\s*\{").unwrap();

    for line in content.lines() {
        if let Some(caps) = fn_regex.captures(line) {
            if let Some(name) = caps.get(1) {
                names.insert(name.as_str().to_string());
            }
        }
    }

    names
}

fn generate_rust_snippet(content: &str) -> String {
    let fn_regex =
        Regex::new(r"^(?P<indent>\s*)fn\s+(?P<name>[A-Za-z_][A-Za-z0-9_]*)\s*\(\)\s*\{").unwrap();
    let lines: Vec<&str> = content.lines().collect();
    let mut indent = "    ".to_string();
    let mut base_name = "test_example".to_string();

    for i in 0..lines.len().saturating_sub(1) {
        if lines[i].trim_start().starts_with("#[test]") {
            if let Some(caps) = fn_regex.captures(lines[i + 1]) {
                if let Some(m) = caps.name("indent") {
                    indent = m.as_str().to_string();
                }
                if let Some(name) = caps.name("name") {
                    base_name = name.as_str().to_string();
                }
                break;
            }
        }
    }

    let existing_names = collect_rust_names(content);
    let new_name = next_name(&existing_names, &base_name, "_");

    format!(
        "{indent}#[test]\n{indent}fn {new_name}() {{\n{indent}    // TODO: Implement test\n{indent}}}\n"
    )
}

fn generate_go_snippet(content: &str) -> String {
    let fn_regex = Regex::new(
        r"^(?P<indent>\s*)func\s+(?P<name>Test[A-Za-z0-9_]*)\s*\(\s*t\s+\*testing\.T\s*\)\s*\{",
    )
    .unwrap();
    let mut indent = String::new();
    let mut base_name = "TestExample".to_string();

    for line in content.lines() {
        if let Some(caps) = fn_regex.captures(line) {
            if let Some(m) = caps.name("indent") {
                indent = m.as_str().to_string();
            }
            if let Some(name) = caps.name("name") {
                base_name = name.as_str().to_string();
            }
            break;
        }
    }

    let existing_names = collect_go_names(content);
    let new_name = next_name(&existing_names, &base_name, "");

    format!(
        "{indent}func {new_name}(t *testing.T) {{\n{indent}    // TODO: Implement test\n{indent}}}\n"
    )
}

fn collect_python_names(content: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    let def_regex = Regex::new(r"^\s*def\s+(test_[A-Za-z0-9_]+)\s*\(").unwrap();

    for line in content.lines() {
        if let Some(caps) = def_regex.captures(line) {
            if let Some(name) = caps.get(1) {
                names.insert(name.as_str().to_string());
            }
        }
    }

    names
}

fn generate_python_snippet(content: &str) -> String {
    let def_regex = Regex::new(r"^(?P<indent>\s*)def\s+(?P<name>test_[A-Za-z0-9_]+)\s*\(").unwrap();
    let mut indent = String::new();
    let mut base_name = "test_example".to_string();

    for line in content.lines() {
        if let Some(caps) = def_regex.captures(line) {
            if let Some(m) = caps.name("indent") {
                indent = m.as_str().to_string();
            }
            if let Some(name) = caps.name("name") {
                base_name = name.as_str().to_string();
            }
            break;
        }
    }

    if indent.is_empty() {
        indent = String::new();
    }

    let existing_names = collect_python_names(content);
    let new_name = next_name(&existing_names, &base_name, "_");

    format!("{indent}def {new_name}():\n{indent}    # TODO: Implement test\n{indent}    pass\n")
}

fn collect_js_ts_names(content: &str) -> HashSet<String> {
    let mut names = HashSet::new();
    let call_regex = Regex::new(r#"^\s*(?:it|test)\s*\(\s*['"]([^'"]+)['"]\s*,"#).unwrap();

    for line in content.lines() {
        if let Some(caps) = call_regex.captures(line) {
            if let Some(name) = caps.get(1) {
                names.insert(name.as_str().to_string());
            }
        }
    }

    names
}

fn generate_js_ts_snippet(content: &str) -> String {
    let call_regex = Regex::new(
        r#"^(?P<indent>\s*)(?P<wrapper>it|test)\s*\(\s*['"](?P<name>[^'"]+)['"]\s*,\s*(?P<async>async\s+)?(?:\(\)\s*=>|function\s*\(\))\s*\{"#,
    )
    .unwrap();
    let mut indent = "  ".to_string();
    let mut wrapper = "it".to_string();
    let mut async_part = String::new();
    let mut base_name = "should create a new test".to_string();

    for line in content.lines() {
        if let Some(caps) = call_regex.captures(line) {
            if let Some(m) = caps.name("indent") {
                indent = m.as_str().to_string();
            }
            if let Some(w) = caps.name("wrapper") {
                wrapper = w.as_str().to_string();
            }
            if let Some(a) = caps.name("async") {
                async_part = a.as_str().to_string();
            }
            if let Some(name) = caps.name("name") {
                base_name = name.as_str().to_string();
            }
            break;
        }
    }

    let existing_names = collect_js_ts_names(content);
    let new_name = next_name(&existing_names, &base_name, " ");

    format!(
        "{indent}{wrapper}('{new_name}', {async_part}() => {{\n{indent}  // TODO: Implement test\n{indent}  expect(true).toBe(true);\n{indent}}});\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_ops::FileSystem;

    #[test]
    fn test_generate_rust_snippet() {
        let content = r#"
#[cfg(test)]
mod tests {
    #[test]
    fn test_example() {
        assert_eq!(1, 1);
    }
}
"#;

        let snippet = generate_rust_snippet(content);
        assert!(snippet.contains("fn test_example_2()") || snippet.contains("fn test_example_3()"));
    }

    #[test]
    fn test_generate_python_snippet() {
        let content = r#"
def test_example():
    assert True
"#;

        let snippet = generate_python_snippet(content);
        assert!(
            snippet.contains("def test_example_2():") || snippet.contains("def test_example_3():")
        );
    }

    #[test]
    fn test_generate_js_ts_snippet() {
        let content = r#"
describe('foo', () => {
  it('should do something', () => {
    expect(true).toBe(true);
  });
});
"#;

        let snippet = generate_js_ts_snippet(content);
        assert!(snippet.contains("it('should do something 2'"));
    }

    #[test]
    fn test_generate_go_snippet() {
        let content = r#"
func TestExample(t *testing.T) {
    t.Fatal("not implemented")
}
"#;

        let snippet = generate_go_snippet(content);
        assert!(
            snippet.contains("func TestExample2(t *testing.T)")
                || snippet.contains("func TestExample3(t *testing.T)")
        );
    }

    #[test]
    fn test_generate_new_test_snippet_requires_test_file() {
        let fs = FileSystem::new_memory();
        let file = Path::new("src/main/java/Foo.java");
        fs.write_file_new(file, "public class Foo {}").unwrap();

        let result = generate_new_test_snippet(&fs, file);
        assert!(result.is_err());
    }

    #[test]
    fn test_generate_new_test_snippet_go() {
        let fs = FileSystem::new_memory();
        let file = Path::new("pkg/foo_test.go");
        fs.write_file_new(file, "package foo\n\nfunc TestExample(t *testing.T) {}")
            .unwrap();

        let result = generate_new_test_snippet(&fs, file).unwrap();
        assert!(result.contains("func TestExample2(t *testing.T)"));
    }
}
