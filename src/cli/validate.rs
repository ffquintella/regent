use colored::*;
use regent::validator::PuppetValidator;
use std::path::Path;

pub struct ValidateCommand;

impl ValidateCommand {
    pub fn execute(path: &Path) -> anyhow::Result<()> {
        // Check module structure
        let required_dirs = vec!["manifests", "metadata.json"];

        let mut has_errors = false;

        for item in &required_dirs {
            let item_path = path.join(item);
            if !item_path.exists() {
                println!("{} Missing required: {}", "✗".red(), item);
                has_errors = true;
            } else {
                println!("{} Found: {}", "✓".green(), item);
            }
        }

        // Validate metadata.json
        if let Ok(metadata) = std::fs::read_to_string(path.join("metadata.json")) {
            match serde_json::from_str::<serde_json::Value>(&metadata) {
                Ok(_) => println!("{} metadata.json is valid JSON", "✓".green()),
                Err(e) => {
                    println!("{} Invalid metadata.json: {}", "✗".red(), e);
                    has_errors = true;
                }
            }
        }

        // Parse every manifest with the very same parser `regent test` uses to
        // load them, so validation can never pass for a module the tester
        // refuses to load.
        if path.join("manifests").is_dir() {
            let syntax = PuppetValidator::new(path)?.check_syntax()?;
            for issue in &syntax.issues {
                println!(
                    "{} {}:{}:{}: {}",
                    "✗".red(),
                    issue.file.display(),
                    issue.line.unwrap_or(0),
                    issue.column.unwrap_or(0),
                    issue.message
                );
                has_errors = true;
            }
            if syntax.issues.is_empty() {
                println!("{} Puppet manifests parse", "✓".green());
            }
        }

        if has_errors {
            Err(anyhow::anyhow!("Validation failed"))
        } else {
            println!("\n{} Module validation passed!", "✓".green().bold());
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(manifest: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("manifests")).unwrap();
        std::fs::write(dir.path().join("metadata.json"), "{}").unwrap();
        std::fs::write(dir.path().join("manifests/init.pp"), manifest).unwrap();
        dir
    }

    #[test]
    fn validate_fails_for_a_manifest_the_tester_cannot_parse() {
        let dir = module("class a {\n}\nclass b inherits {\n}\n");
        assert!(ValidateCommand::execute(dir.path()).is_err());
    }

    #[test]
    fn validate_passes_for_parseable_manifests() {
        let dir = module("class a {\n  notify { 'x': }\n}\n");
        assert!(ValidateCommand::execute(dir.path()).is_ok());
    }
}
