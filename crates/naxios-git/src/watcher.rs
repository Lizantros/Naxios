use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use naxios_core::{CoreError, CoreResult};
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};

pub struct RepoWatcher {
    _watcher: RecommendedWatcher,
    rx: Receiver<notify::Result<Event>>,
}

impl RepoWatcher {
    pub fn watch(path: impl AsRef<Path>) -> CoreResult<Self> {
        let (tx, rx) = mpsc::channel();
        let mut watcher = RecommendedWatcher::new(tx, Config::default())
            .map_err(|e| CoreError::Git(format!("Watcher init failed: {e}")))?;

        watcher
            .watch(path.as_ref(), RecursiveMode::Recursive)
            .map_err(|e| CoreError::Git(format!("Watch failed: {e}")))?;

        Ok(Self {
            _watcher: watcher,
            rx,
        })
    }

    /// Drains pending file system events, ignoring noisy build/git directories.
    /// Returns true if any relevant project file changed.
    pub fn poll_changed(&self) -> bool {
        let mut changed = false;
        while let Ok(res) = self.rx.try_recv() {
            if let Ok(event) = res {
                let relevant = event.paths.iter().any(|p| {
                    let s = p.to_string_lossy();
                    !s.contains("\\.git\\")
                        && !s.contains("/.git/")
                        && !s.contains("\\target\\")
                        && !s.contains("/target/")
                        && !s.contains("\\node_modules\\")
                        && !s.contains("/node_modules/")
                });
                if relevant {
                    changed = true;
                }
            }
        }
        changed
    }
}
