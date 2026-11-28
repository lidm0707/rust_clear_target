/// Benchmark: walkdir (sequential) vs ignore::WalkBuilder (parallel + gitignore)
/// Run: cargo run -p clear_core --example scan_bench -- <root-dir>
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counts {
    cargo_tomls: AtomicUsize,
    target_dirs: AtomicUsize,
}

impl Counts {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            cargo_tomls: AtomicUsize::new(0),
            target_dirs: AtomicUsize::new(0),
        })
    }

    fn report(&self) -> (usize, usize) {
        (
            self.cargo_tomls.load(Ordering::Relaxed),
            self.target_dirs.load(Ordering::Relaxed),
        )
    }
}

fn walkdir_scan(root: &Path) -> (usize, usize, std::time::Duration) {
    let start = Instant::now();
    let mut cargo_tomls = 0usize;
    let mut target_dirs = 0usize;
    for entry in walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
    {
        match entry.file_name().to_str() {
            Some("Cargo.toml") => cargo_tomls += 1,
            Some("target") if entry.file_type().is_dir() => target_dirs += 1,
            _ => {}
        }
    }
    (cargo_tomls, target_dirs, start.elapsed())
}

fn ignore_scan(root: &Path, respect_gitignore: bool) -> (usize, usize, std::time::Duration) {
    let start = Instant::now();
    let counts = Counts::new();

    let mut builder = ignore::WalkBuilder::new(root);
    builder.follow_links(false).hidden(true);
    if respect_gitignore {
        builder.git_ignore(true).git_global(true);
    }
    let walker = builder.build_parallel();

    let counts_for_threads = Arc::clone(&counts);
    walker.run(move || {
        let counts = Arc::clone(&counts_for_threads);
        Box::new(move |entry| {
            if let Ok(entry) = entry {
                match entry.file_name().to_str() {
                    Some("Cargo.toml") => {
                        counts.cargo_tomls.fetch_add(1, Ordering::Relaxed);
                    }
                    Some("target") if entry.file_type().is_some_and(|t| t.is_dir()) => {
                        counts.target_dirs.fetch_add(1, Ordering::Relaxed);
                    }
                    _ => {}
                }
            }
            ignore::WalkState::Continue
        })
    });
    let (cargo_tomls, target_dirs) = counts.report();
    (cargo_tomls, target_dirs, start.elapsed())
}

fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let root = Path::new(&root);

    println!("scanning {} …", root.display());
    println!("warmup pass (page cache)…");
    let _ = walkdir_scan(root);

    let (c1, t1, d1) = walkdir_scan(root);
    println!(
        "walkdir  (sequential)      : {:>10.2?} | Cargo.toml: {} | target dirs: {}",
        d1, c1, t1
    );

    let (c2, t2, d2) = ignore_scan(root, false);
    println!(
        "ignore   (parallel, no gitignore): {:>10.2?} | Cargo.toml: {} | target dirs: {}",
        d2, c2, t2
    );

    let (c3, t3, d3) = ignore_scan(root, true);
    println!(
        "ignore   (parallel, gitignore)   : {:>10.2?} | Cargo.toml: {} | target dirs: {}",
        d3, c3, t3
    );

    if d2.as_secs_f64() > 0.0 {
        println!(
            "speedup vs parallel(no gitignore): {:.1}x",
            d1.as_secs_f64() / d2.as_secs_f64()
        );
    }
    if d3.as_secs_f64() > 0.0 {
        println!(
            "speedup vs parallel(gitignore)   : {:.1}x",
            d1.as_secs_f64() / d3.as_secs_f64()
        );
    }
}
