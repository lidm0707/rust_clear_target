use clear_core::config::Config;
use clear_core::scanner::rust_project_scaner::RustProjectScanner;
use std::error::Error;

use crate::ui::{CleanerTUI, UI};

pub struct App {
    config: Config,
    scanner: RustProjectScanner,
}

impl App {
    pub fn new(mut config: Config) -> Result<Self, Box<dyn Error>> {
        // Load configuration from Cleaner.toml if it exists
        let dir = std::env::current_dir()?;
        let config_path = dir.join("Cleaner.toml");

        if let Err(e) = config.load_cleaner_config(&config_path) {
            eprintln!("Warning: Failed to load Cleaner.toml: {}", e);
        }

        let scanner = RustProjectScanner::new_with_ignores(
            &config.search_paths,
            &config.exclude_patterns,
            &config.ignore_paths,
        )?;

        Ok(App { config, scanner })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn Error>> {
        // The TUI takes over immediately and scans in the background,
        // showing an animated scanning screen until results arrive.
        let mut tui = CleanerTUI::new(
            self.config.clone(),
            std::mem::replace(
                &mut self.scanner,
                RustProjectScanner::new_with_ignores(&[], &[], &[])?,
            ),
        )?;
        tui.run()?;

        Ok(())
    }
}
