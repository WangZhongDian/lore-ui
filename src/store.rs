use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use crate::model::SavedRepo;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub lore_binary: String,
    #[serde(default = "default_true")]
    pub use_shared_store: bool,
    #[serde(default = "default_true")]
    pub auto_refresh: bool,
    #[serde(default = "default_true")]
    pub dark_theme: bool,
}

fn default_true() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lore_binary: "lore".into(),
            use_shared_store: true,
            auto_refresh: true,
            dark_theme: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersistedState {
    #[serde(default)]
    pub repos: Vec<SavedRepo>,
    #[serde(default)]
    pub settings: AppSettings,
    #[serde(default)]
    pub selected_path: Option<String>,
}

pub struct StateStore {
    pub file_path: PathBuf,
}

impl StateStore {
    pub fn load() -> (Self, PersistedState) {
        let dir = dirs::config_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        let folder = dir.join("lore-gpui");
        let file_path = folder.join("state.json");
        let state = fs::read_to_string(&file_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedState>(&s).ok())
            .unwrap_or_default();
        (Self { file_path }, state)
    }

    pub fn save(&self, state: &PersistedState) -> std::io::Result<()> {
        if let Some(parent) = self.file_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(state).unwrap_or_else(|_| "{}".into());
        let tmp = self.file_path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(tmp, &self.file_path)
    }
}
