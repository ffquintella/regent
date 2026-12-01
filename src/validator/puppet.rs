//! Puppet validator - Validates Puppet code and syntax

use crate::validator::lint::{LintIssue, LintLevel, LintResult, LintTool};
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Puppet code validator
pub struct PuppetValidator {
    module_path: PathBuf,
}

impl PuppetValidator {
    /// Create a new Puppet validator
    pub fn new(module_path: impl AsRef<Path>) -> Result<Self> {
        let path = module_path.as_ref().to_path_buf();
        if !path.exists() {
            anyhow::bail!("Module path does not exist: {:?}", path);
        }

        Ok(Self { module_path: path })
    }

    /// Run puppet-lint checks
    pub fn lint(&self) -> Result<LintResult> {
        let mut result = LintResult::new(LintTool::PuppetLint);
        let start = std::time::Instant::now();

        // In a real implementation, this would invoke puppet-lint
        // For now, we'll return a template result that can be integrated
        let manifests_dir = self.module_path.join("manifests");
        if manifests_dir.exists() {
            // Scan for .pp files
            self.scan_puppet_files(&manifests_dir, &mut result)?;
        }

        result.execution_time_ms = start.elapsed().as_millis();
        result.success = result.error_count() == 0;

        Ok(result)
    }

    /// Check Puppet syntax
    pub fn check_syntax(&self) -> Result<LintResult> {
        let mut result = LintResult::new(LintTool::PuppetSyntax);
        let start = std::time::Instant::now();

        // In a real implementation, this would invoke puppet-syntax
        // For now, we'll return a template result
        let manifests_dir = self.module_path.join("manifests");
        if manifests_dir.exists() {
            self.check_puppet_syntax(&manifests_dir, &mut result)?;
        }

        result.execution_time_ms = start.elapsed().as_millis();
        result.success = result.error_count() == 0;

        Ok(result)
    }

    fn scan_puppet_files(&self, dir: &Path, _result: &mut LintResult) -> Result<()> {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "pp").unwrap_or(false) {
                    // Placeholder for actual linting logic
                }
            }
        }
        Ok(())
    }

    /// Parse every manifest with the same parser `regent test` uses to load
    /// them, so validation cannot pass for a module the tester refuses to load.
    fn check_puppet_syntax(&self, dir: &Path, result: &mut LintResult) -> Result<()> {
        let mut files = Vec::new();
        collect_pp_files(dir, &mut files)?;
        files.sort();
        for path in files {
            let source = std::fs::read_to_string(&path)?;
            if let Err(err) = crate::tester::puppet_eval::check_manifest_syntax_detailed(&source) {
                result.add_issue(
                    LintIssue::new(
                        LintLevel::Error,
                        "puppet-syntax".to_string(),
                        format!("{} (near `{}`)", err.message, err.snippet),
                        path.clone(),
                    )
                    .with_line(err.line)
                    .with_column(err.column),
                );
            }
        }
        Ok(())
    }

    /// Get module path
    pub fn module_path(&self) -> &Path {
        &self.module_path
    }
}

fn collect_pp_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_pp_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "pp") {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_puppet_validator_creation() {
        let result = PuppetValidator::new(".");
        assert!(result.is_ok());
    }

    #[test]
    fn test_puppet_validator_invalid_path() {
        let result = PuppetValidator::new("/nonexistent/puppet/path");
        assert!(result.is_err());
    }

    #[test]
    fn test_puppet_lint_result() {
        let validator = PuppetValidator::new(".").unwrap();
        let result = validator.lint();
        assert!(result.is_ok());
        let lint_result = result.unwrap();
        assert_eq!(lint_result.tool, LintTool::PuppetLint);
    }

    #[test]
    fn test_puppet_syntax_result() {
        let validator = PuppetValidator::new(".").unwrap();
        let result = validator.check_syntax();
        assert!(result.is_ok());
        let syntax_result = result.unwrap();
        assert_eq!(syntax_result.tool, LintTool::PuppetSyntax);
    }

    #[test]
    fn test_puppet_validator_getters() {
        let validator = PuppetValidator::new(".").unwrap();
        assert!(validator.module_path().exists());
    }

    #[test]
    fn syntax_check_reports_the_same_parse_errors_as_regent_test() {
        let dir = tempfile::tempdir().unwrap();
        let manifests = dir.path().join("manifests");
        std::fs::create_dir_all(manifests.join("sub")).unwrap();
        std::fs::write(
            manifests.join("ok.pp"),
            "class ok {\n  notify { 'x': }\n}\n",
        )
        .unwrap();
        std::fs::write(
            manifests.join("sub/bad.pp"),
            "# — heading —\nclass bad {\n}\n\nclass worse inherits {\n}\n",
        )
        .unwrap();
        let result = PuppetValidator::new(dir.path())
            .unwrap()
            .check_syntax()
            .unwrap();
        assert!(
            !result.success,
            "a manifest `regent test` rejects must fail validate"
        );
        assert_eq!(result.error_count(), 1);
        let issue = &result.issues[0];
        assert!(issue.file.ends_with("sub/bad.pp"));
        assert_eq!(issue.line, Some(5));
    }
}
