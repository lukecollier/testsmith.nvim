use crate::cli::Language;
use crate::error::TestsmithError;
use crate::resolver::traits::StructureResolver;
use path_clean::PathClean;
use std::path::{Component, Path, PathBuf};

pub struct TypeScriptJestResolver;

impl TypeScriptJestResolver {
    pub fn new() -> Self {
        TypeScriptJestResolver
    }

    fn has_ts_extension(path: &Path) -> bool {
        matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts") | Some("tsx")
        )
    }

    fn is_test_file_name(file_name: &str) -> bool {
        file_name.ends_with(".test.ts")
            || file_name.ends_with(".spec.ts")
            || file_name.ends_with(".test.tsx")
            || file_name.ends_with(".spec.tsx")
    }

    fn test_file_name(source_file_name: &str) -> Result<String, TestsmithError> {
        let (base, extension) = if let Some(stripped) = source_file_name.strip_suffix(".ts") {
            (stripped, ".ts")
        } else if let Some(stripped) = source_file_name.strip_suffix(".tsx") {
            (stripped, ".tsx")
        } else {
            return Err(TestsmithError::InvalidPath {
                path: PathBuf::from(source_file_name),
                reason: "TypeScript source file must end with .ts or .tsx".to_string(),
            });
        };

        Ok(format!("{base}.test{extension}"))
    }

    fn sibling_test_candidates(source_path: &Path) -> Result<Vec<PathBuf>, TestsmithError> {
        let file_name = source_path
            .file_name()
            .ok_or_else(|| TestsmithError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "File has no name".to_string(),
            })?
            .to_str()
            .ok_or_else(|| TestsmithError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "Filename contains invalid UTF-8".to_string(),
            })?;

        let (base, extension) = if let Some(stripped) = file_name.strip_suffix(".ts") {
            (stripped, ".ts")
        } else if let Some(stripped) = file_name.strip_suffix(".tsx") {
            (stripped, ".tsx")
        } else {
            return Err(TestsmithError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "TypeScript source file must end with .ts or .tsx".to_string(),
            });
        };

        let parent = source_path.parent().unwrap_or_else(|| Path::new(""));
        Ok(vec![
            parent.join(format!("{base}.test{extension}")),
            parent.join(format!("{base}.spec{extension}")),
        ])
    }

    fn transform_path(source_path: &Path) -> Result<PathBuf, TestsmithError> {
        let normalized = source_path.clean();
        let file_name = normalized
            .file_name()
            .ok_or_else(|| TestsmithError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "File has no name".to_string(),
            })?
            .to_str()
            .ok_or_else(|| TestsmithError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "Filename contains invalid UTF-8".to_string(),
            })?;

        let test_file_name = Self::test_file_name(file_name)?;

        let mut result = PathBuf::new();
        let mut replaced_src = false;

        for component in normalized.components() {
            match component {
                Component::Normal(part) if part == "src" && !replaced_src => {
                    result.push("tests");
                    replaced_src = true;
                }
                Component::Normal(part) if part == std::ffi::OsStr::new(file_name) => {
                    result.push(test_file_name.clone());
                }
                other => result.push(other.as_os_str()),
            }
        }

        if !replaced_src {
            let parent = normalized.parent().unwrap_or_else(|| Path::new(""));
            result = parent.to_path_buf();
            result.push(test_file_name);
        }

        Ok(result.clean())
    }
}

impl Default for TypeScriptJestResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl StructureResolver for TypeScriptJestResolver {
    fn resolve_test_path(
        &self,
        fs: &crate::file_ops::FileSystem,
        source_path: &Path,
        _language: Language,
    ) -> Result<PathBuf, TestsmithError> {
        if !fs.file_exists(source_path) {
            return Err(TestsmithError::FileNotFound {
                path: source_path.to_path_buf(),
            });
        }

        if !Self::has_ts_extension(source_path) {
            return Err(TestsmithError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "TypeScript/Jest source files must end with .ts or .tsx".to_string(),
            });
        }

        for candidate in Self::sibling_test_candidates(source_path)? {
            if fs.file_exists(&candidate) {
                return Ok(candidate);
            }
        }

        Self::transform_path(source_path)
    }

    fn is_source_path(&self, path: &Path) -> bool {
        if let Some(file_name) = path.file_name().and_then(|name| name.to_str()) {
            Self::has_ts_extension(path) && !Self::is_test_file_name(file_name)
        } else {
            false
        }
    }

    fn is_test_path(&self, path: &Path) -> bool {
        if let Some(file_name) = path.file_name().and_then(|name| name.to_str()) {
            Self::is_test_file_name(file_name)
        } else {
            false
        }
    }

    fn name(&self) -> &'static str {
        "TypeScript Jest"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_ops::FileSystem;
    use std::path::Path;

    #[test]
    fn test_transform_path_replaces_src_with_tests() {
        let source = Path::new("packages/app/src/utils/foo.ts");
        let result = TypeScriptJestResolver::transform_path(source).unwrap();
        let path_str = result.to_str().unwrap();
        assert!(path_str.contains("tests"));
        assert!(path_str.ends_with("foo.test.ts"));
    }

    #[test]
    fn test_transform_path_keeps_sibling_when_no_src() {
        let source = Path::new("foo.ts");
        let result = TypeScriptJestResolver::transform_path(source).unwrap();
        assert_eq!(result.to_str().unwrap(), "foo.test.ts");
    }

    #[test]
    fn test_is_source_path() {
        let resolver = TypeScriptJestResolver::new();
        assert!(resolver.is_source_path(Path::new("src/foo.ts")));
        assert!(resolver.is_source_path(Path::new("src/foo.tsx")));
        assert!(!resolver.is_source_path(Path::new("src/foo.test.ts")));
    }

    #[test]
    fn test_is_test_path() {
        let resolver = TypeScriptJestResolver::new();
        assert!(resolver.is_test_path(Path::new("src/foo.test.ts")));
        assert!(resolver.is_test_path(Path::new("src/foo.spec.tsx")));
        assert!(!resolver.is_test_path(Path::new("src/foo.ts")));
    }

    #[test]
    fn test_resolve_test_path() {
        let fs = FileSystem::new_memory();
        let source = Path::new("src/foo.ts");
        fs.write_file_new(source, "export const foo = 1;").unwrap();

        let resolver = TypeScriptJestResolver::new();
        let result = resolver
            .resolve_test_path(&fs, source, Language::TypeScript)
            .unwrap();
        assert!(result.to_str().unwrap().ends_with("foo.test.ts"));
    }

    #[test]
    fn test_resolve_test_path_prefers_existing_sibling_test() {
        let fs = FileSystem::new_memory();
        let source = Path::new("src/foo.ts");
        let existing_test = Path::new("src/foo.test.ts");

        fs.write_file_new(source, "export const foo = 1;").unwrap();
        fs.write_file_new(existing_test, "describe('foo', () => {});")
            .unwrap();

        let resolver = TypeScriptJestResolver::new();
        let result = resolver
            .resolve_test_path(&fs, source, Language::TypeScript)
            .unwrap();
        assert_eq!(result, existing_test);
    }
}
