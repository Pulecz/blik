//! Load blik's TOML config. v0.1.x reads only keymap overrides. Absent or partial config is fine - the
//! built-in defaults stand. A broken config yields defaults + warnings, NEVER an error: a viewer must open.
//!
//! Shape:
//! ```toml
//! [keys.viewer]
//! space = "prev"     # rebind
//! q = "none"         # unbind a default
//! "ctrl+p" = "next"  # modifiers + quoted key
//! ```

use std::path::{Path, PathBuf};

use crate::input::{Keymap, Mode};

/// The outcome of loading config: the (possibly overridden) keymap, non-fatal warnings to show the user,
/// and the file actually read (if any).
pub struct LoadedConfig {
    pub keymap: Keymap,
    pub warnings: Vec<String>,
    pub path: Option<PathBuf>,
}

/// Default config path: `${XDG_CONFIG_HOME:-~/.config}/blik/config.toml`.
pub fn default_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("blik").join("config.toml"))
}

/// Load config from `explicit` if given, else the default path. A missing DEFAULT file is silent; a missing
/// EXPLICIT file warns. A present-but-broken file warns and falls back to defaults.
pub fn load(explicit: Option<&Path>) -> LoadedConfig {
    let mut keymap = Keymap::defaults();
    let mut warnings = Vec::new();

    let path = match explicit {
        Some(p) => Some(p.to_path_buf()),
        None => default_path(),
    };
    let Some(path) = path else {
        return LoadedConfig {
            keymap,
            warnings,
            path: None,
        };
    };

    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            if explicit.is_some() {
                warnings.push(format!("config: cannot read {}: {e}", path.display()));
            }
            return LoadedConfig {
                keymap,
                warnings,
                path: None,
            };
        }
    };

    let table: toml::Table = match toml::from_str(&text) {
        Ok(t) => t,
        Err(e) => {
            warnings.push(format!("config: {} is not valid TOML: {e}", path.display()));
            return LoadedConfig {
                keymap,
                warnings,
                path: Some(path),
            };
        }
    };

    if let Some(keys) = table.get("keys").and_then(|v| v.as_table()) {
        for (mode_name, mode_val) in keys {
            let mode = match mode_name.as_str() {
                "viewer" => Mode::Viewer,
                other => {
                    warnings.push(format!("config: unknown mode '[keys.{other}]' ignored"));
                    continue;
                }
            };
            let Some(tbl) = mode_val.as_table() else {
                warnings.push(format!("config: [keys.{mode_name}] must be a table"));
                continue;
            };
            let mut entries: Vec<(String, String)> = Vec::new();
            for (k, v) in tbl {
                match v.as_str() {
                    Some(cmd) => entries.push((k.clone(), cmd.to_string())),
                    None => warnings.push(format!(
                        "config: [keys.{mode_name}] '{k}' must map to a string command"
                    )),
                }
            }
            warnings.extend(keymap.apply_table(mode, &entries));
        }
    }

    LoadedConfig {
        keymap,
        warnings,
        path: Some(path),
    }
}
