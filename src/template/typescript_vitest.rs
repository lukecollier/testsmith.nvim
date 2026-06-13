use crate::cli::{Framework, Language};
use crate::error::TestsmithError;
use crate::template::traits::{TemplateContext, TemplateGenerator};
use std::path::Path;

pub struct TypeScriptVitestTemplate;

impl TypeScriptVitestTemplate {
    pub fn new() -> Self {
        TypeScriptVitestTemplate
    }

    /// Extract a display name from a TypeScript source file.
    pub fn extract_subject_name(path: &Path) -> Result<String, TestsmithError> {
        let file_name = path
            .file_name()
            .ok_or_else(|| TestsmithError::ClassNameExtractionError {
                path: path.to_path_buf(),
                reason: "No filename found".to_string(),
            })?
            .to_str()
            .ok_or_else(|| TestsmithError::ClassNameExtractionError {
                path: path.to_path_buf(),
                reason: "Filename contains invalid UTF-8".to_string(),
            })?;

        let stem = if file_name.ends_with(".test.ts") {
            file_name.trim_end_matches(".test.ts")
        } else if file_name.ends_with(".spec.ts") {
            file_name.trim_end_matches(".spec.ts")
        } else if file_name.ends_with(".test.tsx") {
            file_name.trim_end_matches(".test.tsx")
        } else if file_name.ends_with(".spec.tsx") {
            file_name.trim_end_matches(".spec.tsx")
        } else if file_name.ends_with(".ts") {
            file_name.trim_end_matches(".ts")
        } else if file_name.ends_with(".tsx") {
            file_name.trim_end_matches(".tsx")
        } else {
            file_name
        };

        Ok(stem.to_string())
    }
}

impl Default for TypeScriptVitestTemplate {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplateGenerator for TypeScriptVitestTemplate {
    fn generate(&self, context: &TemplateContext) -> Result<String, TestsmithError> {
        let subject_name = if let Some(ref class_name) = context.class_name {
            class_name.clone()
        } else {
            Self::extract_subject_name(&context.source_file_path)?
        };

        let template = format!(
            "import {{ describe, it, expect }} from 'vitest';\n\ndescribe('{subject_name}', () => {{\n  it('should be tested', () => {{\n    // TODO: Implement test\n    expect(true).toBe(true);\n  }});\n}});\n"
        );

        Ok(template)
    }

    fn name(&self) -> &'static str {
        "TypeScript Vitest"
    }

    fn language(&self) -> Language {
        Language::TypeScript
    }

    fn framework(&self) -> Framework {
        Framework::Vitest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_extract_subject_name_ts() {
        let path = Path::new("Foo.ts");
        let subject = TypeScriptVitestTemplate::extract_subject_name(path).unwrap();
        assert_eq!(subject, "Foo");
    }

    #[test]
    fn test_generate_template() {
        let template = TypeScriptVitestTemplate::new();
        let context = TemplateContext::new(
            "src/foo.ts".into(),
            "src/foo.test.ts".into(),
            Language::TypeScript,
            Framework::Vitest,
        );

        let result = template.generate(&context).unwrap();
        assert!(result.contains("from 'vitest'"));
        assert!(result.contains("describe('foo'"));
        assert!(result.contains("expect(true).toBe(true);"));
    }
}
