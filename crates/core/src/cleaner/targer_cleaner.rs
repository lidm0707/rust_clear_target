use std::error::Error;
use std::fs;
use std::path::Path;

use crate::scanner::rust_project::RustProject;
use crate::util::format_bytes;

/// Utility for cleaning up target directories
pub struct TargetCleaner;

impl TargetCleaner {
    /// Cleans a single project's target directory, returning bytes freed.
    /// Error is a `String` so the result can cross thread boundaries.
    pub fn clean_single(project: &RustProject, dry_run: bool) -> Result<u64, String> {
        let Some(target_info) = project.target_info.as_ref() else {
            return Ok(0);
        };

        if dry_run {
            println!(
                "Would delete: {} ({})",
                target_info.path.display(),
                format_bytes(target_info.size_bytes)
            );
            return Ok(target_info.size_bytes);
        }

        Self::delete_target_directory(&target_info.path).map_err(|e| e.to_string())?;
        println!(
            "Deleted: {} ({})",
            target_info.path.display(),
            format_bytes(target_info.size_bytes)
        );
        Ok(target_info.size_bytes)
    }

    /// Clean up target directories for the selected projects
    pub fn clean_selected_projects(
        projects: &[RustProject],
        selected_indices: &[bool],
        dry_run: bool,
    ) -> Result<CleanupResult, Box<dyn Error>> {
        let mut total_freed = 0u64;
        let mut errors = Vec::new();

        for (i, project) in projects.iter().enumerate() {
            if selected_indices.get(i).copied().unwrap_or(false) {
                if let Some(ref target_info) = project.target_info {
                    let _project_name = &project.name;
                    let target_path = &target_info.path;
                    let size = target_info.size_bytes;

                    if dry_run {
                        // Just simulate deletion in dry run mode
                        println!(
                            "Would delete: {} ({})",
                            target_path.display(),
                            format_bytes(size)
                        );
                        total_freed += size;
                    } else {
                        // Actually delete the target directory
                        match Self::delete_target_directory(target_path) {
                            Ok(_) => {
                                println!(
                                    "Deleted: {} ({})",
                                    target_path.display(),
                                    format_bytes(size)
                                );
                                total_freed += size;
                            }
                            Err(e) => {
                                let error =
                                    format!("Failed to delete {}: {}", target_path.display(), e);
                                eprintln!("Error: {}", error);
                                errors.push(error);
                            }
                        }
                    }
                }
            }
        }

        Ok(CleanupResult {
            total_freed,
            errors,
        })
    }

    /// Delete a target directory and all its contents
    fn delete_target_directory(target_path: &Path) -> Result<(), Box<dyn Error>> {
        // Check if the path exists before trying to delete
        if !target_path.exists() {
            return Ok(()); // Already deleted
        }

        // Remove the directory and all its contents
        fs::remove_dir_all(target_path)?;
        Ok(())
    }
}

/// Result of a cleanup operation
#[derive(Debug)]
pub struct CleanupResult {
    /// Total bytes freed
    pub total_freed: u64,
    /// List of errors that occurred
    pub errors: Vec<String>,
}
