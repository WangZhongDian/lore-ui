use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};

use serde_json::Value;

use crate::model::{
    Branch, DeltaFile, HistoryEntry, LoreEvent, RepoInfo, RepoStatus, parse_history,
    str_field,
};

#[derive(Debug, Clone)]
pub enum ProgressEvent {
    Log(String),
    Progress { label: String, ratio: Option<f32> },
    FileDone(String),
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct CommandOutput {
    pub success: bool,
    pub exit_code: i32,
    pub events: Vec<LoreEvent>,
    pub log_lines: Vec<String>,
    pub stdout: String,
    pub stderr: String,
    pub error_message: String,
    pub cancelled: bool,
}

impl CommandOutput {
    pub fn summary(&self, success_text: &str) -> String {
        if self.cancelled {
            return "操作已取消".into();
        }
        if self.success {
            return success_text.to_string();
        }
        if !self.error_message.is_empty() {
            return self.error_message.clone();
        }
        for line in self.log_lines.iter().rev() {
            if !line.trim().is_empty() {
                return line.clone();
            }
        }
        if !self.stderr.trim().is_empty() {
            return self.stderr
                .lines()
                .last()
                .unwrap_or("")
                .trim()
                .to_string();
        }
        format!("命令失败（退出码 {}）", self.exit_code)
    }
}

pub struct LoreBackend {
    pub binary: String,
    pub active_cancel: Arc<Mutex<Option<Arc<std::sync::atomic::AtomicBool>>>>,
}

impl LoreBackend {
    pub fn new(binary: String) -> Arc<Self> {
        Arc::new(Self {
            binary,
            active_cancel: Arc::new(Mutex::new(None)),
        })
    }

    /// Base command with global flags (`--json -P --non-interactive`).


    fn base_command(&self, cwd: Option<&Path>) -> Command {
        let mut cmd = Command::new(&self.binary);
        configure_child_command(&mut cmd);
        cmd.env("LORE_LOG_FILE", "0")
            .env("NO_COLOR", "1")
            .env("TERM", "dumb")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }
        cmd.args(["--json", "-P", "--non-interactive"]);
        cmd
    }

    pub fn run(
        &self,
        cwd: Option<&Path>,
        repo: Option<&Path>,
        offline: bool,
        args: &[String],
        cancel: Option<&Arc<std::sync::atomic::AtomicBool>>,
        progress_tx: Option<&mpsc::Sender<ProgressEvent>>,
    ) -> CommandOutput {
        self.run_with_opts(cwd, repo, offline, false, args, cancel, progress_tx)
    }

    /// Like `run`, with an explicit `--no-block` flag for lightweight background status queries.
    pub fn run_with_opts(
        &self,
        cwd: Option<&Path>,
        repo: Option<&Path>,
        offline: bool,
        no_block: bool,
        args: &[String],
        cancel: Option<&Arc<std::sync::atomic::AtomicBool>>,
        progress_tx: Option<&mpsc::Sender<ProgressEvent>>,
    ) -> CommandOutput {
        self.run_with_timeout(cwd, repo, offline, no_block, args, None, cancel, progress_tx)
    }

    /// Extended runner supporting `--no-block` and an optional wall-clock timeout (seconds).
    /// On timeout the child process is killed and `CommandOutput::cancelled` is set so background
    /// callers can silently skip (e.g. an unreachable remote) without surfacing error toasts.
    pub fn run_with_timeout(
        &self,
        cwd: Option<&Path>,
        repo: Option<&Path>,
        offline: bool,
        no_block: bool,
        args: &[String],
        timeout: Option<std::time::Duration>,
        cancel: Option<&Arc<std::sync::atomic::AtomicBool>>,
        progress_tx: Option<&mpsc::Sender<ProgressEvent>>,
    ) -> CommandOutput {
        let mut cmd = self.base_command(cwd);
        if let Some(repo_path) = repo {
            cmd.arg("--repository").arg(repo_path);
        }
        if offline {
            cmd.arg("--offline");
        }
        if no_block {
            cmd.arg("--no-block");
        }
        cmd.args(args);
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

        let pretty_cmd = format!(
            "lore{} {}",
            repo.map(|r| format!(" --repository {}", r.display()))
                .unwrap_or_default(),
            args.join(" ")
        );
        if let Some(tx) = progress_tx {
            let _ = tx.send(ProgressEvent::Log(format!("$ {pretty_cmd}")));
        }

        let child = cmd.spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                return CommandOutput {
                    success: false,
                    exit_code: -1,
                    events: Vec::new(),
                    log_lines: vec![format!("无法启动 lore CLI: {e}")],
                    stdout: String::new(),
                    stderr: e.to_string(),
                    error_message: format!("无法启动 lore CLI（{}）: {e}", self.binary),
                    cancelled: false,
                };
            }
        };

        let stdout = child.stdout.take().expect("piped stdout");
        let stderr = child.stderr.take().expect("piped stderr");

        let events = Arc::new(Mutex::new(Vec::new()));
        let logs = Arc::new(Mutex::new(Vec::new()));
        let raw_stdout = Arc::new(Mutex::new(String::new()));
        let raw_stderr = Arc::new(Mutex::new(String::new()));

        let out_events = events.clone();
        let out_logs = logs.clone();
        let out_raw = raw_stdout.clone();
        let out_tx = progress_tx.cloned();
        let out_handle = std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                let mut raw = out_raw.lock().unwrap();
                if raw.len() < 2_000_000 {
                    raw.push_str(&line);
                    raw.push('\n');
                }
                if let Some(ev) = LoreEvent::parse_line(&line) {
                    emit_progress_for_event(&ev, &out_tx);
                    out_events.lock().unwrap().push(ev);
                } else {
                    out_logs.lock().unwrap().push(line.clone());
                    if let Some(tx) = &out_tx {
                        let _ = tx.send(ProgressEvent::Log(line));
                    }
                }
            }
        });

        let err_logs = logs.clone();
        let err_raw = raw_stderr.clone();
        let err_tx = progress_tx.cloned();
        let err_handle = std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                let mut raw = err_raw.lock().unwrap();
                if raw.len() < 2_000_000 {
                    raw.push_str(&line);
                    raw.push('\n');
                }
                err_logs.lock().unwrap().push(line.clone());
                if let Some(tx) = &err_tx {
                    let _ = tx.send(ProgressEvent::Log(line));
                }
            }
        });

        let local_cancel = cancel
            .cloned()
            .or_else(|| self.active_cancel.lock().ok().and_then(|g| g.clone()));
        let started_at = std::time::Instant::now();
        let mut cancelled = false;
        let mut timed_out = false;
        let mut reaped: Option<std::process::ExitStatus> = None;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    reaped = Some(status);
                    break;
                }
                Ok(None) => {
                    if local_cancel.as_ref().is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
                        cancelled = true;
                        let _ = child.kill();
                        break;
                    }
                    if timeout.is_some_and(|t| started_at.elapsed() >= t) {
                        timed_out = true;
                        cancelled = true;
                        let _ = child.kill();
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                Err(_) => break,
            }
        }
        let status: Option<std::process::ExitStatus> = match reaped {
            Some(s) => Some(s),
            None => child.wait().ok(),
        };
        let _ = out_handle.join();
        let _ = err_handle.join();

        let events = Arc::try_unwrap(events)
            .map(|m| m.into_inner().unwrap())
            .unwrap_or_else(|arc| arc.lock().unwrap().clone());
        let log_lines = logs.lock().unwrap().clone();
        let stdout_str = raw_stdout.lock().unwrap().clone();
        let stderr_str = raw_stderr.lock().unwrap().clone();
        let exit_code = status.and_then(|s| s.code()).unwrap_or(-1);

        let mut error_message = String::new();
        for ev in &events {
            if ev.tag_name == "complete" {
                let status_val = ev.data.get("status").and_then(Value::as_i64).unwrap_or(0);
                if status_val != 0 {
                    let msg = ev
                        .data
                        .get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !msg.is_empty() {
                        error_message = clean_lore_message(msg);
                    }
                }
            } else if ev.tag_name == "error" {
                let msg = str_field(&ev.data, "message");
                if !msg.is_empty() {
                    error_message = clean_lore_message(&msg);
                }
            }
        }

        // `lore commit` on a repository without a remote can exit 0 or 111 *after*
        // committing (the post-commit username resolution hits auth on the missing remote).
        // The CLI itself returns 0 whenever the commit command body succeeded (`commit_result == 0`).
        // Since we can read revisionCommitRevision / fileStageRevision, we expose `events` so callers
        // can also verify specific outcome events.
        let code_ok = exit_code == 0;
        let success = !cancelled && (code_ok || is_benign_post_commit_exit(args, &events, exit_code));

        if !cancelled && !success && error_message.is_empty() {
            for line in log_lines.iter().rev() {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    error_message = clean_lore_message(trimmed);
                    break;
                }
            }
        }

        CommandOutput {
            success,
            exit_code,
            events,
            log_lines,
            stdout: stdout_str,
            stderr: stderr_str,
            error_message: if timed_out {
                format!("命令超时（{}秒）", timeout.map(|t| t.as_secs()).unwrap_or(0))
            } else {
                error_message
            },
            cancelled,
        }
    }

    pub fn run_simple(
        &self,
        repo: &Path,
        offline: bool,
        args: &[&str],
    ) -> CommandOutput {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        self.run(Some(repo), Some(repo), offline, &owned, None, None)
    }
}

fn is_benign_post_commit_exit(args: &[String], events: &[LoreEvent], exit_code: i32) -> bool {
    // Only exit 111 ("No remote configured") after a successful commit.
    let is_commit = args.windows(2).any(|w| w[0] == "commit" || (w[0] == "revision" && w[1] == "commit"))
        || args.iter().any(|a| a == "commit");
    if !is_commit || exit_code != 111 {
        return false;
    }
    let committed = events.iter().any(|e| e.tag_name == "revisionCommitRevision");
    let first_complete_ok = events
        .iter()
        .filter(|e| e.tag_name == "complete")
        .next()
        .and_then(|e| e.data.get("status").and_then(Value::as_i64))
        == Some(0);
    committed && first_complete_ok
}

fn clean_lore_message(msg: &str) -> String {
    let first = msg.lines().next().unwrap_or(msg).trim();
    first.to_string()
}

fn emit_progress_for_event(ev: &LoreEvent, tx: &Option<mpsc::Sender<ProgressEvent>>) {
    let Some(tx) = tx else { return };
    let d = &ev.data;
    match ev.tag_name.as_str() {
        "log" => {
            let level = str_field(d, "level");
            let msg = str_field(d, "message");
            let short: String = msg.lines().next().unwrap_or("").to_string();
            if level != "error" && !short.is_empty() {
                let _ = tx.send(ProgressEvent::Log(format!("[{level}] {short}")));
            }
        }
        "repositoryCloneProgress" | "revisionCommitProgress" | "revisionSyncProgress" => {
            if let Some(count) = d.get("count") {
                let transferred = count
                    .get("bytesTransferred")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let total = count.get("bytesTotal").and_then(Value::as_u64).unwrap_or(0);
                let complete = count
                    .get("fileComplete")
                    .or_else(|| count.get("fileCountComplete"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let file_count = count.get("fileCount").and_then(Value::as_u64).unwrap_or(0);
                let ratio = if total > 0 {
                    Some((transferred as f32 / total as f32).clamp(0.0, 1.0))
                } else if file_count > 0 && complete > 0 {
                    Some((complete as f32 / file_count as f32).clamp(0.0, 1.0))
                } else {
                    None
                };
                let label = if total > 0 {
                    format!(
                        "已传输 {} / {}（完成 {}/{} 文件）",
                        crate::model::format_size(transferred),
                        crate::model::format_size(total),
                        complete,
                        file_count
                    )
                } else if file_count > 0 {
                    format!("正在处理文件 {complete}/{file_count}")
                } else {
                    "正在准备数据…".to_string()
                };
                let _ = tx.send(ProgressEvent::Progress { label, ratio });
            }
        }
        "fileStageFile" | "fileUnstageFile" => {
            let path = str_field(d, "path");
            if !path.is_empty() {
                let _ = tx.send(ProgressEvent::FileDone(path));
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// High-level queries
// ---------------------------------------------------------------------------

/// Exit code returned by Lore when `--no-block` finds the repository already in use.
pub const LORE_NO_BLOCK_EXIT_CODE: i32 = 55;

/// True when a background non-blocking query skipped because another `lore` command holds the
/// repository lock, or timed out waiting on an unreachable remote. Callers should keep the previous
/// UI state and retry on the next cycle instead of clearing files or showing errors.
pub fn is_transient_status_skip(out: &CommandOutput) -> bool {
    out.exit_code == LORE_NO_BLOCK_EXIT_CODE
        || out.cancelled
        || (!out.success && out.events.iter().any(|e| e.tag_name == "complete" && e.data.get("status").and_then(Value::as_i64) == Some(55)))
}

/// Local working-tree status (`--offline --no-block`): fast and never blocked on remote connectivity
/// or another `lore` process holding the repository lock.
pub fn query_local_status(backend: &LoreBackend, path: &Path, scan: bool) -> CommandOutput {
    let mut args: Vec<String> = if scan {
        vec!["status".into(), "--scan".into()]
    } else {
        vec!["status".into()]
    };
    if scan {
        args.push("--check-dirty".into());
    }
    backend.run_with_timeout(
        Some(path),
        Some(path),
        true,
        true,
        &args,
        Some(std::time::Duration::from_secs(20)),
        None,
        None,
    )
}

/// Remote-only status (`status --revision-only`, online, `--no-block`): queries remote reachability and
/// remote revision counters so ahead/behind badges can be updated independently of file scanning.
/// Bounded by a 15s timeout so an offline/unreachable server never hangs the UI refresh loop.
pub fn query_remote_status(backend: &LoreBackend, path: &Path) -> CommandOutput {
    let args: Vec<String> = vec!["status".into(), "--revision-only".into()];
    backend.run_with_timeout(
        Some(path),
        Some(path),
        false,
        true,
        &args,
        Some(std::time::Duration::from_secs(15)),
        None,
        None,
    )
}

pub fn parse_status_output(out: &CommandOutput) -> Option<RepoStatus> {
    if !out.events.iter().any(|e| e.tag_name == "repositoryStatusRevision") {
        return None;
    }
    Some(RepoStatus::from_events(&out.events))
}

pub fn query_repo_info(backend: &LoreBackend, path: &Path) -> (RepoInfo, String) {
    let mut info = RepoInfo::default();
    let mut remote_url = String::new();

    let cfg = backend.run_simple(path, true, &["repository", "config", "get", "remote_url"]);
    for ev in &cfg.events {
        if ev.tag_name == "repositoryConfigGet" {
            remote_url = str_field(&ev.data, "value");
        }
    }
    info.remote_url = remote_url.clone();

    let meta = backend.run_simple(path, true, &["repository", "metadata", "get"]);
    if meta.events.iter().any(|e| e.tag_name == "metadata") {
        info = RepoInfo::from_events(&meta.events);
        if info.remote_url.is_empty() {
            info.remote_url = remote_url.clone();
        }
    }

    // Local fallback for repository name: read root directory name or metadata.
    if info.name == "未命名仓库" || info.name.is_empty() {
        info.name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
    }

    // Try `repository info` (with URL if we know it) to refresh description/default branch from remote.

    // Try reading branch default name locally if empty.
    if info.default_branch_name.is_empty() {
        let bl = query_branches(backend, path, false);
        info.default_branch_name = bl.iter().find(|b| b.is_current).map(|b| b.name.clone()).unwrap_or_else(|| "main".into());
    }

    (info, remote_url)
}

pub fn query_branches(backend: &LoreBackend, path: &Path, remote: bool) -> Vec<Branch> {
    let args: Vec<String> = if remote {
        vec!["branch".into(), "list".into(), "--remote".into()]
    } else {
        vec!["branch".into(), "list".into()]
    };
    let out = backend.run_with_opts(Some(path), Some(path), !remote, true, &args, None, None);
    let mut branches: Vec<Branch> = Vec::new();
    for ev in &out.events {
        if ev.tag_name == "branchListEntry" {
            branches.push(Branch::from_value(&ev.data, remote));
        }
    }
    branches
}

pub fn query_history(
    backend: &LoreBackend,
    path: &Path,
    branch: Option<&str>,
    length: usize,
    offline: bool,
) -> Vec<HistoryEntry> {
    let mut args = vec!["history".to_string(), length.to_string()];
    if let Some(b) = branch {
        if !b.is_empty() {
            args.push("--branch".into());
            args.push(b.to_string());
        }
    }
    let owned = args;
    let out = backend.run(Some(path), Some(path), offline, &owned, None, None);
    parse_history(&out.events)
}

/// Diff a working-tree file (`git diff` equivalent, includes unstaged changes vs current revision).
pub fn query_working_diff(backend: &LoreBackend, path: &Path, rel_path: &str) -> String {
    let out = backend.run(
        Some(path),
        Some(path),
        true,
        &["diff".into(), "--".into(), rel_path.into()],
        None,
        None,
    );
    let mut patch = String::new();
    for ev in &out.events {
        if ev.tag_name == "fileDiff" {
            if !patch.is_empty() {
                patch.push('\n');
            }
            if let Some(p) = ev.data.get("patch").and_then(Value::as_str) {
                patch.push_str(p);
            }
        }
    }
    if patch.is_empty() && !out.success {
        patch = format!("无法获取差异：{}", out.summary("无文本差异"));
    }
    patch
}

/// Revision diff between two revisions (used for commit details and revision-to-worktree diff).
pub fn query_revision_diff(
    backend: &LoreBackend,
    path: &Path,
    source: Option<&str>,
    target: Option<&str>,
    rel_path: Option<&str>,
) -> (Vec<DeltaFile>, Vec<(String, String)>) {
    let mut args: Vec<String> = vec!["diff".into()];
    if let Some(s) = source.filter(|s| !s.is_empty()) {
        args.push("--source".into());
        args.push(s.to_string());
    }
    if let Some(t) = target.filter(|t| !t.is_empty()) {
        args.push("--target".into());
        args.push(t.to_string());
    }
    if let Some(p) = rel_path {
        args.push("--".into());
        args.push(p.to_string());
    }
    // Allow network only when source/target are remote? Revision hashes of local history live locally;
    // immutable data might need remote hydration — keep online so hydration works if remote exists.
    let out = backend.run(Some(path), Some(path), false, &args, None, None);
    let deltas = out
        .events
        .iter()
        .filter(|e| e.tag_name == "revisionDiffFile")
        .map(|e| DeltaFile::from_value(&e.data))
        .collect();
    let mut patches = Vec::new();
    for ev in &out.events {
        if ev.tag_name == "fileDiff" {
            let p = ev.data.get("path").and_then(Value::as_str).unwrap_or("").to_string();
            let patch = ev.data.get("patch").and_then(Value::as_str).unwrap_or("").to_string();
            patches.push((p, patch));
        }
    }
    (deltas, patches)
}

pub fn parse_revision_info_delta(out: &CommandOutput) -> (Option<HistoryEntry>, Vec<DeltaFile>) {
    let mut entry = None;
    let mut deltas = Vec::new();
    for ev in &out.events {
        match ev.tag_name.as_str() {
            "revisionInfo" => {
                let mut h = HistoryEntry::from_value(&ev.data);
                h.number = ev.data.get("revisionNumber").and_then(Value::as_u64).unwrap_or(h.number);
                entry = Some(h);
            }
            "metadata" => {
                if let Some(h) = entry.as_mut() {
                    h.apply_metadata(
                        &str_field(&ev.data, "key"),
                        ev.data.get("value").unwrap_or(&Value::Null),
                    );
                }
            }
            "revisionInfoDelta" => deltas.push(DeltaFile::from_value(&ev.data)),
            _ => {}
        }
    }
    (entry, deltas)
}

pub fn query_revision_details(
    backend: &LoreBackend,
    path: &Path,
    revision: &str,
    parent: Option<&str>,
) -> (Option<HistoryEntry>, Vec<DeltaFile>, Vec<(String, String)>, Option<String>) {
    let info_out = backend.run_simple(path, true, &["revision", "info", revision, "--delta"]);
    let (mut info, deltas) = parse_revision_info_delta(&info_out);
    if info.as_ref().map(|i| i.message.is_empty()).unwrap_or(true) {
        // Offline info may miss remote metadata; pull locally from branch info or just keep what we have.
    }

    // Diff between parent and revision. For root commit there is no parent hash in diff --source,
    // so `revision info --delta` already gives us the file list; build a synthetic new-file summary or
    // attempt diff with `@<number>` against `@0` only when parent exists.
    let parent_sig = parent.filter(|p| !p.is_empty() && p.chars().any(|c| c != '0'));
    let (files_from_diff, patches) = if let Some(p) = parent_sig {
        query_revision_diff(backend, path, Some(p), Some(revision), None)
    } else {
        (Vec::new(), Vec::new())
    };

    let _ = &mut info;
    let error = if !info_out.success && info.is_none() {
        Some(info_out.summary("读取提交信息失败"))
    } else {
        None
    };

    let mut final_deltas = if files_from_diff.is_empty() { deltas } else { files_from_diff };
    // Hide parent directory entries that already have file descendants listed.
    let paths: Vec<String> = final_deltas.iter().map(|d| d.path.clone()).collect();
    final_deltas.retain(|d| {
        let prefix = format!("{}/", d.path);
        !paths.iter().any(|p| p != &d.path && p.starts_with(&prefix))
    });
    (info, final_deltas, patches, error)
}

#[allow(dead_code)]
pub fn is_lore_repository(dir: &Path) -> bool {
    dir.join(".lore").is_dir()
}

/// Check whether a directory is inside a Lore repository (walk up ancestors).
pub fn find_lore_root(dir: &Path) -> Option<PathBuf> {
    let mut cur = Some(dir);
    while let Some(p) = cur {
        if p.join(".lore").is_dir() {
            return Some(p.to_path_buf());
        }
        cur = p.parent();
    }
    None
}

#[allow(dead_code)]
pub fn repo_lock_acquired_or_conflicts(backend: &LoreBackend, path: &Path) -> Option<Vec<(String, String, String)>> {
    // Optional lock listing: not wired to startup because lock service needs auth on some servers.
    let out = backend.run_simple(path, false, &["lock", "query"]);
    if !out.events.iter().any(|e| e.tag_name.starts_with("lock")) {
        return None;
    }
    let mut list = Vec::new();
    for ev in &out.events {
        if ev.tag_name == "lockFileQuery" || ev.tag_name == "lockFileStatus" {
            list.push((
                str_field(&ev.data, "path"),
                str_field(&ev.data, "owner"),
                str_field(&ev.data, "branch"),
            ));
        }
    }
    Some(list)
}

/// Discard local modifications to a single path using `lore reset <path>` (no `--purge` so untracked files are kept).
#[allow(dead_code)]
pub fn reset_paths(backend: &LoreBackend, path: &Path, paths: &[String]) -> CommandOutput {
    let mut args: Vec<String> = vec!["reset".into()];
    args.extend(paths.iter().cloned());
    backend.run(Some(path), Some(path), true, &args, None, None)
}

/// Read a file header preview (for binary / non-diff files).
#[allow(dead_code)]
pub fn read_local_preview(repo: &Path, rel: &str, max_bytes: usize) -> Option<String> {
    let full = repo.join(rel);
    let meta = std::fs::metadata(&full).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let mut f = std::fs::File::open(&full).ok()?;
    let mut buf = vec![0u8; max_bytes.min(meta.len() as usize)];
    let n = f.read(&mut buf).ok()?;
    buf.truncate(n);
    if buf.contains(&0) {
        return Some(format!(
            "二进制文件（大小 {}），无文本预览。",
            crate::model::format_size(meta.len())
        ));
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StatusFile;

    #[test]
    fn lore_root_detection() {
        let base = std::env::temp_dir().join(format!("lore-ui-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(base.join("repo/.lore"));
        let sub = base.join("repo/sub/dir");
        let _ = std::fs::create_dir_all(&sub);
        assert_eq!(find_lore_root(&sub), Some(base.join("repo")));
        assert!(!is_lore_repository(&sub));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn classify_status_json_unit() {
        let status = StatusFile {
            path: "a".into(),
            from_path: "".into(),
            size: 1,
            action: "keep".into(),
            is_dir: false,
            staged: false,
            dirty: true,
            conflict: false,
            conflict_unresolved: false,
        };
        assert_eq!(status.badge(), "M");
    }
}

/// Apply flags that prevent spawning console windows (`lore.exe` conhost popup) on Windows
/// when invoked from a GUI application. On Unix it also detaches process group if needed.
pub fn configure_child_command(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
