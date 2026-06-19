use crate::cli::{Framework, Language};
use crate::error::TestsmithError;
use crate::template::traits::{TemplateContext, TemplateGenerator};
use regex::Regex;
use std::fs;
use std::path::Path;

pub struct GoTestTemplate;

impl GoTestTemplate {
    pub fn new() -> Self {
        GoTestTemplate
    }

    pub fn extract_package_name_from_content(content: &str) -> Option<String> {
        let package_regex = Regex::new(r"^\s*package\s+([A-Za-z_][A-Za-z0-9_]*)\s*$").unwrap();

        for line in content.lines() {
            if let Some(caps) = package_regex.captures(line) {
                if let Some(package_name) = caps.get(1) {
                    return Some(package_name.as_str().to_string());
                }
            }
        }

        None
    }

    pub fn extract_package_name(source_path: &Path) -> Result<Option<String>, TestsmithError> {
        let content =
            fs::read_to_string(source_path).map_err(|e| TestsmithError::FileReadError {
                path: source_path.to_path_buf(),
                source: e,
            })?;

        Ok(Self::extract_package_name_from_content(&content))
    }
}

impl Default for GoTestTemplate {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplateGenerator for GoTestTemplate {
    fn generate(&self, context: &TemplateContext) -> Result<String, TestsmithError> {
        let package_name = context
            .package_name
            .as_ref()
            .cloned()
            .unwrap_or_else(|| "main".to_string());

        Ok(format!(
            "package {package_name}\n\nimport \"testing\"\n\nfunc TestExample(t *testing.T) {{\n    // TODO: Implement test\n}}\n"
        ))
    }

    fn name(&self) -> &'static str {
        "Go Test"
    }

    fn language(&self) -> Language {
        Language::Go
    }

    fn framework(&self) -> Framework {
        Framework::GoTest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_extract_package_name() {
        let mut temp_file = NamedTempFile::new().unwrap();
        let content = "package foo\n\nfunc Foo() {}";
        temp_file.write_all(content.as_bytes()).unwrap();
        temp_file.flush().unwrap();

        let package_name = GoTestTemplate::extract_package_name(temp_file.path()).unwrap();
        assert_eq!(package_name, Some("foo".to_string()));
    }

    #[test]
    fn test_generate_template_with_package() {
        let template = GoTestTemplate::new();
        let context = TemplateContext::new(
            "foo.go".into(),
            "foo_test.go".into(),
            Language::Go,
            Framework::GoTest,
        )
        .with_package_name("foo".to_string());

        let result = template.generate(&context).unwrap();
        assert!(result.contains("package foo"));
        assert!(result.contains("import \"testing\""));
        assert!(result.contains("func TestExample(t *testing.T)"));
    }
}
