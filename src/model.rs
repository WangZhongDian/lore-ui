use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One NDJSON line emitted by `lore --json`: `{"tagName":"...","data":{...}}`.
#[derive(Debug, Clone)]
pub struct LoreEvent {
    pub tag_name: String,
    pub data: Value,
}

#[derive(Deserialize)]
struct RawEvent {
    #[serde(rename = "tagName")]
    tag_name: Option<String>,
    data: Option<Value>,
}

impl LoreEvent {
    pub fn parse_line(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        if !trimmed.starts_with('{') {
            return None;
        }
        let raw: RawEvent = serde_json::from_str(trimmed).ok()?;
        Some(Self {
            tag_name: raw.tag_name?,
            data: raw.data.unwrap_or(Value::Null),
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavedRepo {
    pub path: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub remote_url: String,
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct StatusFile {
    pub path: String,
    pub from_path: String,
    pub size: u64,
    /// Lore action: "add" | "delete" | "keep" | "move" | "copy".
    pub action: String,
    pub is_dir: bool,
    pub staged: bool,
    pub dirty: bool,
    pub conflict: bool,
    pub conflict_unresolved: bool,
}

impl StatusFile {
    pub fn from_value(v: &Value) -> Self {
        Self {
            path: str_field(v, "path"),
            from_path: str_field(v, "fromPath"),
            size: v.get("size").and_then(Value::as_u64).unwrap_or(0),
            action: {
                let a = str_field(v, "action");
                if a.is_empty() { "keep".into() } else { a }
            },
            is_dir: v.get("type").and_then(Value::as_str) == Some("directory"),
            staged: bool_field(v, "flagStaged"),
            dirty: bool_field(v, "flagDirty"),
            conflict: bool_field(v, "flagConflict"),
            conflict_unresolved: bool_field(v, "flagConflictUnresolved"),
        }
    }

    /// Short badge label shown before the file path.
    pub fn badge(&self) -> &'static str {
        if self.conflict_unresolved {
            return "U";
        }
        match self.action.as_str() {
            "add" => "A",
            "delete" => "D",
            "move" => "R",
            "copy" => "C",
            _ => "M",
        }
    }

    pub fn action_label(&self) -> &'static str {
        match self.action.as_str() {
            "add" => "新增",
            "delete" => "删除",
            "move" => "移动",
            "copy" => "复制",
            _ => "修改",
        }
    }

    pub fn display_path(&self) -> String {
        if !self.from_path.is_empty() && self.from_path != self.path {
            format!("{} -> {}", self.from_path, self.path)
        } else if self.is_dir {
            format!("{}/", self.path)
        } else {
            self.path.clone()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RepoStatus {
    pub repository_id: String,
    pub branch_id: String,
    pub branch_name: String,
    pub revision: String,
    pub revision_number: u64,
    pub revision_staged: String,
    pub revision_local_number: u64,
    pub revision_remote_number: u64,
    pub local_ahead: u64,
    pub remote_ahead: u64,
    pub remote_available: bool,
    pub remote_authorized: bool,
    pub remote_branch_exist: bool,
    pub staged: Vec<StatusFile>,
    pub unstaged: Vec<StatusFile>,
    pub conflicts: Vec<StatusFile>,
}

impl RepoStatus {
    pub fn from_events(events: &[LoreEvent]) -> Self {
        let mut out = Self::default();
        for ev in events {
            match ev.tag_name.as_str() {
                "repositoryStatusRevision" => {
                    let d = &ev.data;
                    out.repository_id = str_field(d, "repository");
                    out.branch_id = str_field(d, "branch");
                    out.branch_name = str_field(d, "branchName");
                    out.revision = str_field(d, "revision");
                    out.revision_number = u64_field(d, "revisionNumber");
                    out.revision_staged = str_field(d, "revisionStaged");
                    out.revision_local_number = u64_field(d, "revisionLocalNumber");
                    out.revision_remote_number = u64_field(d, "revisionRemoteNumber");
                    out.local_ahead = u64_field(d, "isLocalAhead");
                    out.remote_ahead = u64_field(d, "isRemoteAhead");
                    out.remote_available = u8_bool(d, "remoteAvailable");
                    out.remote_authorized = u8_bool(d, "remoteAuthorized");
                    out.remote_branch_exist = u8_bool(d, "remoteBranchExist");
                }
                "repositoryStatusFile" => {
                    let file = StatusFile::from_value(&ev.data);
                    if file.conflict_unresolved {
                        out.conflicts.push(file.clone());
                    }
                    if file.staged {
                        out.staged.push(file);
                    } else {
                        out.unstaged.push(file);
                    }
                }
                _ => {}
            }
        }
        // Lore emits dirty/staged parent directory markers alongside the files inside them.
        // Hide parent directory rows that already have child entries so the list reads like Git.
        let drop_parent_dirs = |list: &mut Vec<StatusFile>| {
            let paths: Vec<String> = list.iter().map(|f| f.path.clone()).collect();
            list.retain(|f| {
                if !f.is_dir {
                    return true;
                }
                let prefix = format!("{}/", f.path);
                !paths.iter().any(|p| p != &f.path && p.starts_with(&prefix))
            });
        };
        drop_parent_dirs(&mut out.staged);
        drop_parent_dirs(&mut out.unstaged);
        out.staged.sort_by(|a, b| a.path.cmp(&b.path));
        out.unstaged.sort_by(|a, b| a.path.cmp(&b.path));
        out.conflicts.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    #[allow(dead_code)]
    pub fn has_staged_revision(&self) -> bool {
        !self.revision_staged.is_empty()
            && !self.revision_staged.chars().all(|c| c == '0')
            && self.revision_staged != self.revision
    }

    #[allow(dead_code)]
    pub fn is_dirty(&self) -> bool {
        !self.unstaged.is_empty() || !self.conflicts.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct RepoInfo {
    pub name: String,
    pub remote_url: String,
    pub repository_id: String,
    pub default_branch_name: String,
    pub description: String,
    pub created_ms: u64,
}

impl Default for RepoInfo {
    fn default() -> Self {
        Self {
            name: "未命名仓库".into(),
            remote_url: String::new(),
            repository_id: String::new(),
            default_branch_name: String::new(),
            description: String::new(),
            created_ms: 0,
        }
    }
}

impl RepoInfo {
    pub fn from_events(events: &[LoreEvent]) -> Self {
        let mut out = Self::default();
        for ev in events {
            if ev.tag_name == "repositoryData" {
                let d = &ev.data;
                out.name = non_empty(str_field(d, "name")).unwrap_or_else(|| "Lore 仓库".into());
                out.remote_url = str_field(d, "remoteUrl");
                out.repository_id = str_field(d, "id");
                out.default_branch_name = str_field(d, "defaultBranchName");
                out.description = str_field(d, "description");
                out.created_ms = u64_field(d, "created");
            } else if ev.tag_name == "metadata" {
                let key = str_field(&ev.data, "key");
                let val = metadata_string(ev.data.get("value").unwrap_or(&Value::Null));
                match key.as_str() {
                    "name" if !val.is_empty() => out.name = val,
                    "description" => out.description = val,
                    "default-branch-name" => out.default_branch_name = val,
                    "creator" if !val.is_empty() => {}
                    "created" => {
                        if let Some(v) = ev.data.get("value").and_then(|v| v.get("data")).and_then(Value::as_u64) {
                            out.created_ms = v;
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct Branch {
    pub name: String,
    pub id: String,
    pub latest: String,
    pub is_current: bool,
    pub is_remote: bool,
    pub archived: bool,
}

impl Branch {
    pub fn from_value(v: &Value, is_remote: bool) -> Self {
        Self {
            name: str_field(v, "name"),
            id: str_field(v, "id"),
            latest: str_field(v, "latest"),
            is_current: bool_field(v, "isCurrent"),
            is_remote: is_remote || v.get("location").and_then(Value::as_str) == Some("remote"),
            archived: bool_field(v, "archived"),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct HistoryEntry {
    pub revision: String,
    pub number: u64,
    pub parents: Vec<String>,
    pub message: String,
    pub timestamp_ms: u64,
    pub branch_id: String,
    pub is_merge: bool,
}

impl HistoryEntry {
    pub fn from_value(v: &Value) -> Self {
        let mut parents: Vec<String> = v
            .get("parent")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        let merge_hash = parents.get(1).cloned().unwrap_or_default();
        let is_merge = merge_hash.chars().any(|c| c != '0');
        if parents.len() > 1 {
            parents.truncate(1);
        }
        Self {
            revision: str_field(v, "revision"),
            number: u64_field(v, "revisionNumber"),
            parents,
            message: String::new(),
            timestamp_ms: 0,
            branch_id: String::new(),
            is_merge,
        }
    }

    pub fn apply_metadata(&mut self, key: &str, data: &Value) {
        match key {
            "message" => self.message = metadata_string(data),
            "timestamp" => {
                self.timestamp_ms = data.get("data").and_then(Value::as_u64).unwrap_or(0);
            }
            "branch" => self.branch_id = metadata_string(data),
            _ => {}
        }
    }

    pub fn short_hash(&self) -> String {
        self.revision.chars().take(10).collect()
    }

    pub fn display_message(&self) -> String {
        if self.message.trim().is_empty() {
            if self.is_merge {
                "(合并提交)".to_string()
            } else {
                "(无提交说明)".to_string()
            }
        } else {
            self.message.lines().next().unwrap_or("").to_string()
        }
    }
}

/// Parse `revisionHistoryEntry` followed by `metadata` events into entries.
pub fn parse_history(events: &[LoreEvent]) -> Vec<HistoryEntry> {
    let mut entries: Vec<HistoryEntry> = Vec::new();
    for ev in events {
        match ev.tag_name.as_str() {
            "revisionHistoryEntry" | "revisionCommitRevision" => {
                entries.push(HistoryEntry::from_value(&ev.data));
            }
            "metadata" => {
                if let Some(last) = entries.last_mut() {
                    let key = str_field(&ev.data, "key");
                    last.apply_metadata(&key, ev.data.get("value").unwrap_or(&Value::Null));
                }
            }
            _ => {}
        }
    }
    entries
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DeltaFile {
    pub path: String,
    pub from_path: String,
    pub action: String,
    pub flag_modify: bool,
    pub size: u64,
}

impl DeltaFile {
    pub fn from_value(v: &Value) -> Self {
        let action = str_field(v, "action");
        let flag_modify = bool_field(v, "flagModify");
        Self {
            path: str_field(v, "path"),
            from_path: str_field(v, "fromPath"),
            action: if action == "keep" && flag_modify {
                "modify".into()
            } else {
                action
            },
            flag_modify,
            size: v.get("size").and_then(Value::as_u64).unwrap_or(0),
        }
    }

    pub fn badge(&self) -> &'static str {
        match self.action.as_str() {
            "add" => "A",
            "delete" => "D",
            "move" => "R",
            "copy" => "C",
            _ => "M",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Header,
    Hunk,
    Add,
    Delete,
    Context,
    Meta,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

pub fn parse_patch(patch: &str) -> Vec<DiffLine> {
    let mut lines = Vec::new();
    let mut in_hunk = false;
    for line in patch.lines() {
        let kind = if line.starts_with("--- ") || line.starts_with("+++ ") {
            DiffLineKind::Header
        } else if line.starts_with("@@") {
            in_hunk = true;
            DiffLineKind::Hunk
        } else if in_hunk && line.starts_with('+') {
            DiffLineKind::Add
        } else if in_hunk && line.starts_with('-') {
            DiffLineKind::Delete
        } else if in_hunk && (line.starts_with(' ') || line.is_empty()) {
            DiffLineKind::Context
        } else {
            DiffLineKind::Meta
        };
        lines.push(DiffLine {
            kind,
            text: line.to_string(),
        });
    }
    lines
}

pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

pub fn format_timestamp(ms: u64) -> String {
    if ms == 0 {
        return String::new();
    }
    // Convert ms since Unix epoch to civil date without external time crates (UTC+8 friendly local offset).
    let secs = (ms / 1000) as i64 + local_utc_offset_secs();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}")
}

fn local_utc_offset_secs() -> i64 {
    std::env::var("TZ").ok().and_then(|_| None).unwrap_or(8 * 3600)
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as i64, d as i64)
}

pub fn str_field(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

pub fn u64_field(v: &Value, key: &str) -> u64 {
    v.get(key)
        .and_then(Value::as_u64)
        .or_else(|| v.get(key).and_then(Value::as_str)?.parse().ok())
        .unwrap_or(0)
}

pub fn bool_field(v: &Value, key: &str) -> bool {
    match v.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) != 0,
        _ => false,
    }
}

fn u8_bool(v: &Value, key: &str) -> bool {
    bool_field(v, key)
}

fn metadata_string(value: &Value) -> String {
    match value.get("tagName").and_then(Value::as_str) {
        Some("string") | Some("context") => value
            .get("data")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        Some("numeric") => value
            .get("data")
            .and_then(Value::as_u64)
            .map(|n| n.to_string())
            .unwrap_or_default(),
        _ => value
            .get("data")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    }
}

fn non_empty(s: String) -> Option<String> {
    if s.trim().is_empty() { None } else { Some(s) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_status_and_history() {
        let lines = r#"{"tagName":"repositoryStatusRevision","data":{"branchName":"main","revision":"abc","revisionNumber":3,"revisionStaged":"def","revisionLocalNumber":3,"revisionRemoteNumber":4,"isLocalAhead":1,"isRemoteAhead":2,"remoteAvailable":1,"remoteBranchExist":1}}
{"tagName":"repositoryStatusFile","data":{"path":"b.txt","size":6,"action":"keep","type":"file","flagStaged":false,"flagDirty":true}}
{"tagName":"repositoryStatusFile","data":{"path":"a.txt","size":3,"action":"add","type":"file","flagStaged":true,"flagDirty":true}}"#;
        let events: Vec<_> = lines.lines().filter_map(LoreEvent::parse_line).collect();
        let st = RepoStatus::from_events(&events);
        assert_eq!(st.branch_name, "main");
        assert_eq!(st.staged.len(), 1);
        assert_eq!(st.unstaged.len(), 1);
        assert!(st.remote_ahead == 2 && st.local_ahead == 1);
    }

    #[test]
    fn patch_kinds() {
        let p = "--- a/f\n+++ b/f\n@@ -1 +1,2 @@\n-old\n+new\n+new2\n ctx\n";
        let lines = parse_patch(p);
        assert_eq!(lines[2].kind, DiffLineKind::Hunk);
        assert_eq!(lines[3].kind, DiffLineKind::Delete);
        assert_eq!(lines[4].kind, DiffLineKind::Add);
        assert_eq!(lines[6].kind, DiffLineKind::Context);
    }
}
