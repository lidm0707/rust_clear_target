use std::sync::mpsc;
use std::{
    error::Error,
    path::{Path, PathBuf},
};

use crate::scanner::{rust_project::RustProject, target_finder::TargetFinder};

pub struct RustProjectScanner {
    search_paths: Vec<PathBuf>,
    exclude_patterns: Vec<String>,
    ignore_paths: Vec<PathBuf>,
}

impl RustProjectScanner {
    /// Creates a new scanner with the specified search paths and exclusion patterns
    #[allow(dead_code)]
    pub fn new(
        search_paths: &[PathBuf],
        exclude_patterns: &[String],
    ) -> Result<Self, Box<dyn Error>> {
        Self::new_with_ignores(search_paths, exclude_patterns, &[])
    }

    /// Creates a new scanner with the specified search paths, exclusion patterns, and ignore paths
    pub fn new_with_ignores(
        search_paths: &[PathBuf],
        exclude_patterns: &[String],
        ignore_paths: &[PathBuf],
    ) -> Result<Self, Box<dyn Error>> {
        // Validate search paths exist
        for path in search_paths {
            if !path.exists() {
                return Err(format!("Search path does not exist: {:?}", path).into());
            }
        }

        Ok(Self {
            search_paths: search_paths.to_vec(),
            exclude_patterns: exclude_patterns.to_vec(),
            ignore_paths: ignore_paths.to_vec(),
        })
    }

    /// Scans all configured paths for Rust projects with target directories
    pub fn find_projects(&self) -> Result<Vec<RustProject>, Box<dyn Error>> {
        let mut projects = Vec::new();

        // Filter out paths that should be ignored
        let filtered_paths: Vec<&PathBuf> = self
            .search_paths
            .iter()
            .filter(|path| !self.is_ignored_path(path))
            .collect();

        for path in filtered_paths {
            projects.extend(self.scan_path(path)?);
        }

        Ok(projects)
    }

    /// Scans a single path for Rust projects using a parallel walker.
    /// Gitignore/hidden rules stay off so results match a full traversal;
    /// filtering is done by our own exclude/ignore config.
    fn scan_path(&self, path: &Path) -> Result<Vec<RustProject>, Box<dyn Error>> {
        let (tx, rx) = mpsc::channel();
        let tx = std::sync::Arc::new(tx);
        let exclude_patterns = self.exclude_patterns.clone();
        let ignore_paths = self.ignore_paths.clone();

        let mut builder = ignore::WalkBuilder::new(path);
        builder.follow_links(false).hidden(false).git_ignore(false);
        let walker = builder
            .filter_entry(move |entry| {
                !is_excluded(entry.path(), &exclude_patterns)
                    && !is_ignored(entry.path(), &ignore_paths)
            })
            .build_parallel();

        let tx_for_run = std::sync::Arc::clone(&tx);
        walker.run(move || {
            let tx = std::sync::Arc::clone(&tx_for_run);
            Box::new(move |entry| {
                if let Ok(entry) = entry {
                    if entry.file_name() == "Cargo.toml" {
                        let cargo_path = entry.path();
                        let project_path = cargo_path.parent().unwrap_or(cargo_path);
                        if let Ok(project) = RustProject::from_path(project_path) {
                            if let Ok(target_info) = TargetFinder::find_target_info(project_path) {
                                let _ = tx.send(project.with_target_info(target_info));
                            }
                        }
                    }
                }
                ignore::WalkState::Continue
            })
        });
        drop(tx);

        let mut projects: Vec<RustProject> = rx.into_iter().collect();
        projects.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(projects)
    }
}

/// Checks if a path should be excluded from scanning
fn is_excluded(path: &Path, patterns: &[String]) -> bool {
    let path_str = path.to_string_lossy();

    for pattern in patterns {
        if path_str.contains(pattern) {
            return true;
        }
    }

    false
}

impl RustProjectScanner {
    /// Checks if a path should be ignored based on the ignore_paths list
    fn is_ignored_path(&self, path: &Path) -> bool {
        is_ignored(path, &self.ignore_paths)
    }
}

/// Checks if a path should be ignored based on an ignore list (thread-safe, no self borrow)
fn is_ignored(path: &Path, ignore_paths: &[PathBuf]) -> bool {
    for ignore_path in ignore_paths {
        if path
            .to_string_lossy()
            .as_ref()
            .contains(ignore_path.to_string_lossy().as_ref())
        {
            return true;
        }

        // Add trailing slash to avoid matching similar names
        let normalized_path = path.to_string_lossy();
        let normalized_ignore = ignore_path.to_string_lossy();
        let ignore_with_slash = format!("{}/", normalized_ignore);

        if normalized_path.starts_with(&ignore_with_slash) {
            return true;
        }

        if normalized_path.starts_with(&normalized_ignore.as_ref()) {
            if normalized_path.len() == normalized_ignore.len() {
                return true; // Exact match
            }

            // Check if the next character after the match is a separator
            if normalized_path.chars().nth(normalized_ignore.len()) == Some('/')
                || normalized_path.chars().nth(normalized_ignore.len())
                    == Some(std::path::MAIN_SEPARATOR)
            {
                return true;
            }
        }
    }

    false
}
