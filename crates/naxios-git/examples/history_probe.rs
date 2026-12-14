//! Read a generated fixture through the same service used by the desktop.
use naxios_git::GitService;
use std::{path::PathBuf, time::Instant};

fn main() {
    let repo = PathBuf::from(std::env::args_os().nth(1).expect("fixture directory"));
    let start = Instant::now();
    let rows = GitService::inspect(&repo, "history", "100", "").unwrap();
    let encoded = serde_json::to_string(&rows).unwrap();
    println!("{}", start.elapsed().as_secs_f64() * 1000.0);
    println!("{encoded}");
}
