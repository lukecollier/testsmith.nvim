use crate::cli::Language;
use crate::error::TestsmithError;
use crate::resolver::traits::StructureResolver;
use path_clean::PathClean;
use std::path::{Path, PathBuf};

pub struct GoResolver;

impl GoResolver {
    pub fn new() -> Self {
        GoResolver
    }

    fn has_go_extension(path: &Path) -> bool {
        matches!(path.extension().and_then(|ext| ext.to_str()), Some("go"))
    }

    fn is_test_file_name(file_name: &str) -> bool {
        file_name.ends_with("_test.go")
    }

    fn test_file_name(source_file_name: &str) -> Result<String, TestsmithError> {
        let base =
            source_file_name
                .strip_suffix(".go")
                .ok_or_else(|| TestsmithError::InvalidPath {
                    path: PathBuf::from(source_file_name),
                    reason: "Go source file must end with .go".to_string(),
                })?;

        Ok(format!("{base}_test.go"))
    }

    fn sibling_test_candidate(source_path: &Path) -> Result<PathBuf, TestsmithError> {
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

        let parent = source_path.parent().unwrap_or_else(|| Path::new(""));
        Ok(parent.join(Self::test_file_name(file_name)?))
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
        let mut result = normalized
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .to_path_buf();
        result.push(test_file_name);
        Ok(result.clean())
    }
}

impl Default for GoResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl StructureResolver for GoResolver {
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

        if !Self::has_go_extension(source_path) {
            return Err(TestsmithError::InvalidPath {
                path: source_path.to_path_buf(),
                reason: "Go source files must end with .go".to_string(),
            });
        }

        let candidate = Self::sibling_test_candidate(source_path)?;
        if fs.file_exists(&candidate) {
            return Ok(candidate);
        }

        Self::transform_path(source_path)
    }

    fn is_source_path(&self, path: &Path) -> bool {
        if let Some(file_name) = path.file_name().and_then(|name| name.to_str()) {
            Self::has_go_extension(path) && !Self::is_test_file_name(file_name)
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
        "Go Test"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_ops::FileSystem;
    use std::path::Path;

    #[test]
    fn test_transform_path() {
        let source = Path::new("pkg/foo.go");
        let result = GoResolver::transform_path(source).unwrap();
        assert_eq!(result.to_str().unwrap(), "pkg/foo_test.go");
    }

    #[test]
    fn test_is_source_path() {
        let resolver = GoResolver::new();
        assert!(resolver.is_source_path(Path::new("pkg/foo.go")));
        assert!(!resolver.is_source_path(Path::new("pkg/foo_test.go")));
    }

    #[test]
    fn test_is_test_path() {
        let resolver = GoResolver::new();
        assert!(resolver.is_test_path(Path::new("pkg/foo_test.go")));
        assert!(!resolver.is_test_path(Path::new("pkg/foo.go")));
    }

    #[test]
    fn test_resolve_test_path() {
        let fs = FileSystem::new_memory();
        let source = Path::new("pkg/foo.go");
        fs.write_file_new(source, "package foo\n").unwrap();

        let resolver = GoResolver::new();
        let result = resolver
            .resolve_test_path(&fs, source, Language::Go)
            .unwrap();
        assert_eq!(result.to_str().unwrap(), "pkg/foo_test.go");
    }

    #[test]
    fn test_resolve_test_path_prefers_existing_sibling_test() {
        let fs = FileSystem::new_memory();
        let source = Path::new("pkg/foo.go");
        let existing_test = Path::new("pkg/foo_test.go");

        fs.write_file_new(source, "package foo\n").unwrap();
        fs.write_file_new(existing_test, "package foo\n").unwrap();

        let resolver = GoResolver::new();
        let result = resolver
            .resolve_test_path(&fs, source, Language::Go)
            .unwrap();
        assert_eq!(result, existing_test);
    }
}
