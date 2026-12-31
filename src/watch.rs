use std::path::{Component, Path, PathBuf};

use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// Filter out internal VCS metadata directories (`.lore`, `.git`) so the check is independent of
/// `/` vs `\` separators on Linux/macOS/Windows (and even if separators come from mixed sources).
pub fn is_ignored_metadata_path(path: &Path) -> bool {
    let name_is_meta = |s: &std::ffi::OsStr| {
        let s = s.to_string_lossy();
        s.eq_ignore_ascii_case(".lore") || s.eq_ignore_ascii_case(".git")
    };
    if path.components().any(|c| match c {
        Component::Normal(name) => name_is_meta(name),
        _ => false,
    }) {
        return true;
    }
    path.to_string_lossy()
        .split(['/', '\\'])
        .any(|seg| seg.eq_ignore_ascii_case(".lore") || seg.eq_ignore_ascii_case(".git"))
}

/// Only mutating filesystem events (create/modify/remove, or `Any` on imprecise backends) should
/// trigger a status scan. Pure `Access` events (open/read/close) are ignored — otherwise running
/// `lore status --scan` (which reads files) could re-trigger itself on platforms reporting reads.
pub fn is_mutating_event(event: &Event) -> bool {
    !matches!(event.kind, EventKind::Access(_) | EventKind::Other)
}

pub fn event_paths_affect_worktree(repo_root: &Path, event: &Event) -> bool {
    if !is_mutating_event(event) {
        return false;
    }
    if event.paths.is_empty() {
        return false;
    }
    event
        .paths
        .iter()
        .any(|p| p.starts_with(repo_root) && !is_ignored_metadata_path(p))
}

/// Holds a live `notify` OS watcher and its event receiver.
///
/// Cross-platform notes:
/// - Linux uses inotify, macOS uses FSEvents, Windows uses `ReadDirectoryChangesW` via `notify`.
/// - `with_follow_symlinks(false)` avoids following symlinks/junctions into huge external trees
///   (or loops) on both Windows and Unix.
/// - Keeping the watcher alive in `LoreApp` means dropping it (on repo switch / app close) cleanly
///   unregisters all OS watches and closes handles (important on Windows so directory handles are
///   never left open against `lore switch` / `lore sync`).
pub struct RepoWatcher {
    pub repo_path: PathBuf,
    rx: std::sync::mpsc::Receiver<notify::Result<Event>>,
    _watcher: RecommendedWatcher,
}

impl RepoWatcher {
    pub fn start(repo_root: &Path) -> notify::Result<Self> {
        let root_for_filter = repo_root.to_path_buf();
        let (tx, rx) = std::sync::mpsc::channel::<notify::Result<Event>>();
        let mut watcher = RecommendedWatcher::new(
            move |res: notify::Result<Event>| {
                if let Ok(ev) = &res {
                    if !ev.paths.iter().any(|p| p.starts_with(&root_for_filter)) {
                        return;
                    }
                }
                let _ = tx.send(res);
            },
            Config::default().with_follow_symlinks(false),
        )?;
        watcher.watch(repo_root, RecursiveMode::Recursive)?;

        Ok(Self {
            repo_path: repo_root.to_path_buf(),
            rx,
            _watcher: watcher,
        })
    }

    pub fn try_recv(&self) -> Option<notify::Result<Event>> {
        self.rx.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{AccessKind, CreateKind, ModifyKind};

    #[test]
    fn metadata_paths_are_ignored_cross_platform() {
        assert!(is_ignored_metadata_path(Path::new("/repo/.lore/mutable/index")));
        assert!(is_ignored_metadata_path(Path::new("C:\\Users\\dev\\repo\\.lore\\lock")));
        assert!(is_ignored_metadata_path(Path::new("/repo/.git/index")));
        assert!(!is_ignored_metadata_path(Path::new("/repo/src/main.rs")));
        assert!(!is_ignored_metadata_path(Path::new("/repo/lore-notes.txt")));
        assert!(!is_ignored_metadata_path(Path::new("/repo/my.lore.txt")));
    }

    #[test]
    fn access_events_do_not_trigger_rescans() {
        let root = Path::new("/repo");
        let access = Event::new(EventKind::Access(AccessKind::Read)).add_path(root.join("a.txt"));
        assert!(!event_paths_affect_worktree(root, &access));

        let write = Event::new(EventKind::Modify(ModifyKind::Data(notify::event::DataChange::Content)))
            .add_path(root.join("a.txt"));
        assert!(event_paths_affect_worktree(root, &write));

        let create_in_lore = Event::new(EventKind::Create(CreateKind::File))
            .add_path(root.join(".lore").join("lock"));
        assert!(!event_paths_affect_worktree(root, &create_in_lore));
    }
}
