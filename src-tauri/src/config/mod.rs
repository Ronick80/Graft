use crate::error::{GraftError, GraftResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub theme: String,
    pub follow_system_theme: bool,
    pub ui_font_size: u8,
    pub mono_font_size: u8,
    pub mono_font_family: String,
    pub ui_zoom: f32,
    pub diff_mode: String,
    pub diff_context_lines: u32,
    pub ignore_whitespace: bool,
    pub keymap_preset: String,
    pub show_command_log_on_error: bool,
    pub dev_mode: bool,
    pub sidebar_open: bool,
    pub default_shell: Option<String>,
    pub external_diff_tool: Option<String>,
    pub external_merge_tool: Option<String>,
    pub custom_diff_command: Option<String>,
    pub custom_merge_command: Option<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "graft-dark".to_string(),
            follow_system_theme: false,
            ui_font_size: 14,
            mono_font_size: 14,
            mono_font_family: "'Cascadia Code', 'JetBrains Mono', 'Fira Code', Consolas, monospace"
                .to_string(),
            ui_zoom: 1.0,
            diff_mode: "unified".to_string(),
            diff_context_lines: 3,
            ignore_whitespace: false,
            keymap_preset: "modern".to_string(),
            show_command_log_on_error: true,
            dev_mode: false,
            sidebar_open: true,
            default_shell: None,
            external_diff_tool: None,
            external_merge_tool: None,
            custom_diff_command: None,
            custom_merge_command: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenTabState {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    pub open_tabs: Vec<OpenTabState>,
    pub active_tab_path: Option<String>,
    pub recent_repos: Vec<String>,
    pub sidebar_width: Option<u32>,
    pub detail_height_ratio: Option<f32>,
    pub bottom_drawer_open: Option<bool>,
    pub bottom_drawer_height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomThemeDefinition {
    pub id: String,
    pub name: String,
    pub base: String, // "dark" | "light"
    pub tokens: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeybindingsConfig {
    pub preset: String, // "modern" | "git-extensions"
    pub overrides: BTreeMap<String, String>,
}

impl Default for KeybindingsConfig {
    fn default() -> Self {
        Self {
            preset: "modern".to_string(),
            overrides: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigPathsInfo {
    pub config_dir: String,
    pub themes_dir: String,
    pub settings_path: String,
    pub keybindings_path: String,
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    root_dir: PathBuf,
}

impl ConfigStore {
    pub fn new() -> GraftResult<Self> {
        let base = dirs::config_dir()
            .ok_or_else(|| GraftError::Other("Could not determine OS config directory".into()))?;
        let root_dir = base.join("graft");
        Self::with_root(root_dir)
    }

    pub fn with_root(root_dir: PathBuf) -> GraftResult<Self> {
        fs::create_dir_all(&root_dir)?;
        fs::create_dir_all(root_dir.join("themes"))?;
        Ok(Self { root_dir })
    }

    pub fn root_dir(&self) -> &PathBuf {
        &self.root_dir
    }

    pub fn load_settings(&self) -> GraftResult<AppSettings> {
        let path = self.root_dir.join("settings.json");
        if !path.exists() {
            return Ok(AppSettings::default());
        }
        let raw = fs::read_to_string(&path)?;
        match serde_json::from_str(&raw) {
            Ok(s) => Ok(s),
            Err(_) => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> GraftResult<()> {
        let path = self.root_dir.join("settings.json");
        let json = serde_json::to_string_pretty(settings)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn load_session(&self) -> GraftResult<SessionState> {
        let path = self.root_dir.join("session.json");
        if !path.exists() {
            return Ok(SessionState::default());
        }
        let raw = fs::read_to_string(&path)?;
        match serde_json::from_str(&raw) {
            Ok(s) => Ok(s),
            Err(_) => Ok(SessionState::default()),
        }
    }

    pub fn save_session(&self, session: &SessionState) -> GraftResult<()> {
        let path = self.root_dir.join("session.json");
        let json = serde_json::to_string_pretty(session)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn load_custom_themes(&self) -> GraftResult<Vec<CustomThemeDefinition>> {
        let themes_dir = self.root_dir.join("themes");
        let mut themes = Vec::new();
        if !themes_dir.exists() {
            return Ok(themes);
        }
        for entry in fs::read_dir(&themes_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Ok(raw) = fs::read_to_string(&path) {
                    if let Ok(theme) = serde_json::from_str::<CustomThemeDefinition>(&raw) {
                        themes.push(theme);
                    }
                }
            }
        }
        themes.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(themes)
    }

    pub fn load_keybindings(&self) -> GraftResult<KeybindingsConfig> {
        let path = self.root_dir.join("keybindings.json");
        if !path.exists() {
            return Ok(KeybindingsConfig::default());
        }
        let raw = fs::read_to_string(&path)?;
        match serde_json::from_str(&raw) {
            Ok(kb) => Ok(kb),
            Err(_) => Ok(KeybindingsConfig::default()),
        }
    }

    pub fn save_keybindings(&self, kb: &KeybindingsConfig) -> GraftResult<()> {
        let path = self.root_dir.join("keybindings.json");
        let json = serde_json::to_string_pretty(kb)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn config_paths(&self) -> ConfigPathsInfo {
        ConfigPathsInfo {
            config_dir: self.root_dir.to_string_lossy().into_owned(),
            themes_dir: self.root_dir.join("themes").to_string_lossy().into_owned(),
            settings_path: self.root_dir.join("settings.json").to_string_lossy().into_owned(),
            keybindings_path: self
                .root_dir
                .join("keybindings.json")
                .to_string_lossy()
                .into_owned(),
        }
    }

    pub fn export_sample_theme(&self) -> GraftResult<String> {
        let path = self.root_dir.join("themes").join("custom-emerald.json");
        let mut tokens = BTreeMap::new();
        for (k, v) in [
            ("--bg-canvas", "#0b1210"),
            ("--bg-surface", "#101b18"),
            ("--bg-elevated", "#172622"),
            ("--bg-hover", "#1f322d"),
            ("--bg-active", "#264038"),
            ("--bg-selection", "rgba(52, 211, 153, 0.18)"),
            ("--border-subtle", "#1f332d"),
            ("--border-strong", "#2f4d44"),
            ("--text-primary", "#e6f4ef"),
            ("--text-secondary", "#9ec2b6"),
            ("--text-muted", "#688c80"),
            ("--accent", "#34d399"),
            ("--accent-strong", "#10b981"),
            ("--accent-contrast", "#041510"),
            ("--success", "#4ade80"),
            ("--warning", "#fbbf24"),
            ("--danger", "#f87171"),
            ("--info", "#38bdf8"),
        ] {
            tokens.insert(k.to_string(), v.to_string());
        }
        let sample = CustomThemeDefinition {
            id: "custom-emerald".to_string(),
            name: "Custom Emerald".to_string(),
            base: "dark".to_string(),
            tokens,
        };
        fs::write(&path, serde_json::to_string_pretty(&sample)?)?;
        Ok(path.to_string_lossy().into_owned())
    }
}
