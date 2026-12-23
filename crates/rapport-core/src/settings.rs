//! App preferences. They are not secret and some are needed before the vault
//! is unlocked (theme, auto-lock), so they live in a small JSON file next to
//! the vault instead of inside it.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::invalid;
use crate::Result;

pub const IDLE_MINUTES_RANGE: std::ops::RangeInclusive<u64> = 1..=24 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `system`, `light` or `dark`.
    pub theme: String,
    /// `pink`, `teal`, `lavender`, `sky` or `mint`.
    pub accent: String,
    /// `comfortable` or `compact`.
    pub density: String,
    /// Lock after this many minutes without activity.
    pub idle_minutes: u64,
    /// Lock as soon as the window is hidden or minimised.
    pub lock_on_hide: bool,
    /// No longer used: topics aren't shown on the Landscape. Kept so older
    /// settings files still load.
    pub landscape_show_topics: bool,
    /// No longer used: relationships have their own Network view.
    pub landscape_show_relationships: bool,
    /// Let AI assistants on this computer use the vault (over MCP) while it
    /// is unlocked.
    pub ai_access: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent: "pink".into(),
            density: "comfortable".into(),
            idle_minutes: 5,
            lock_on_hide: false,
            landscape_show_topics: true,
            landscape_show_relationships: true,
            ai_access: false,
        }
    }
}

const THEMES: &[&str] = &["system", "light", "dark"];
const ACCENTS: &[&str] = &["pink", "teal", "lavender", "sky", "mint"];
const DENSITIES: &[&str] = &["comfortable", "compact"];

fn one_of(field: &str, value: &str, allowed: &[&str]) -> Result<()> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        invalid(format!(
            "{field} must be one of {}, got {value:?}",
            allowed.join(", ")
        ))
    }
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        one_of("theme", &self.theme, THEMES)?;
        one_of("accent", &self.accent, ACCENTS)?;
        one_of("density", &self.density, DENSITIES)?;
        if !IDLE_MINUTES_RANGE.contains(&self.idle_minutes) {
            return invalid("auto-lock must be between 1 and 1440 minutes");
        }
        Ok(())
    }

    /// Reads settings; a missing, unreadable or invalid file gives defaults
    /// (unknown values are reset one by one, so one bad field doesn't wipe the rest).
    pub fn load(path: impl AsRef<Path>) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(mut s) = serde_json::from_str::<Settings>(&text) else {
            return Self::default();
        };
        let d = Self::default();
        if !THEMES.contains(&s.theme.as_str()) {
            s.theme = d.theme;
        }
        if !ACCENTS.contains(&s.accent.as_str()) {
            s.accent = d.accent;
        }
        if !DENSITIES.contains(&s.density.as_str()) {
            s.density = d.density;
        }
        if !IDLE_MINUTES_RANGE.contains(&s.idle_minutes) {
            s.idle_minutes = d.idle_minutes;
        }
        s
    }

    /// Validates and writes atomically (temp file + rename).
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        self.validate()?;
        let path = path.as_ref();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        let json =
            serde_json::to_string_pretty(self).map_err(|e| crate::Error::Invalid(e.to_string()))?;
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}
