//! **mod_config** block: the settings files of BepInEx mods.
//!
//! A BepInEx plugin writes its settings to `BepInEx/config/<guid>.cfg`,
//! most often the first time the game runs with it. Each setting comes with
//! comments that describe it:
//!
//! ```text
//! ## Settings file was created by plugin Cool Mod v1.2.0
//! ## Plugin GUID: com.author.cool
//!
//! [General]
//!
//! ## Speed of the player.
//! # Setting type: Single
//! # Default value: 1
//! # Acceptable value range: From 0.5 to 3
//! Speed = 1
//! ```
//!
//! They give each setting its field (switch, number, list, text). A change
//! rewrites the value's line only: comments, order and line endings stay as
//! the plugin wrote them.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

/// Folder of the settings files, relative to the game.
pub const FOLDER: &str = "BepInEx/config";

/// Beyond this, not a settings file.
const MAX_SIZE: u64 = 4 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("this settings file isn't there anymore: the game may have removed it")]
    NotFound,
    #[error("“{0}” isn't a settings file of this game")]
    BadName(String),
    #[error("this setting isn't in the file anymore: the mod may have changed it")]
    UnknownSetting,
    #[error("{0}")]
    Invalid(String),
    #[error("Unalia couldn't read or save this settings file")]
    Io(#[source] io::Error),
}

/// A settings file in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFile {
    /// File name in [`FOLDER`], e.g. `com.author.cool.cfg`.
    pub name: String,
    /// Plugin that wrote it, from its first line.
    pub plugin: Option<String>,
    pub version: Option<String>,
}

/// A settings file, read.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(flatten)]
    pub file: ConfigFile,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub name: String,
    pub settings: Vec<Setting>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub key: String,
    /// As written in the file.
    pub value: String,
    pub description: String,
    pub default: Option<String>,
    pub kind: Kind,
    /// Line of the value in the file.
    #[serde(skip)]
    line: usize,
}

/// Field that edits a setting.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Kind {
    Toggle,
    Number {
        integer: bool,
        min: Option<f64>,
        max: Option<f64>,
    },
    /// One of `values`, or several separated by commas (`several`, flags).
    Choice { values: Vec<String>, several: bool },
    Text,
}

/// The game's settings files, by plugin name. No folder yet: none.
pub fn list(game_dir: &Path) -> Result<Vec<ConfigFile>, ConfigError> {
    let entries = match fs::read_dir(game_dir.join(FOLDER)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(ConfigError::Io(e)),
    };
    let mut files: Vec<ConfigFile> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            check_name(&name).ok()?;
            let text = read_text(&entry.path()).ok()?;
            Some(parse(name, &text).0.file)
        })
        .collect();
    files.sort_by_cached_key(|f| label(f).to_lowercase());
    Ok(files)
}

/// Name shown for a file: its plugin, or the file name without `.cfg`.
pub fn label(file: &ConfigFile) -> &str {
    file.plugin
        .as_deref()
        .unwrap_or_else(|| file.name.get(..file.name.len() - 4).unwrap_or(&file.name))
}

pub fn read(game_dir: &Path, name: &str) -> Result<Config, ConfigError> {
    let path = path_of(game_dir, name)?;
    Ok(parse(name.to_owned(), &read_text(&path)?).0)
}

/// Gives `key` of `section` the value `value`, checked against its kind,
/// and returns the setting as written.
pub fn set(game_dir: &Path, name: &str, section: &str, key: &str, value: &str) -> Result<Setting, ConfigError> {
    let path = path_of(game_dir, name)?;
    let text = read_text(&path)?;
    let (config, mut file) = parse(name.to_owned(), &text);
    let mut setting = config
        .sections
        .into_iter()
        .find(|s| s.name == section)
        .and_then(|s| s.settings.into_iter().find(|s| s.key == key))
        .ok_or(ConfigError::UnknownSetting)?;
    let value = checked(&setting.kind, value)?;
    let line = &mut file.lines[setting.line];
    let at = line.find('=').ok_or(ConfigError::UnknownSetting)?;
    *line = format!("{} = {value}", line[..at].trim_end());
    write(&path, &file.to_text())?;
    setting.value = value;
    Ok(setting)
}

/// `value` as the plugin reads it, or why it can't take it.
fn checked(kind: &Kind, value: &str) -> Result<String, ConfigError> {
    let value = value.trim();
    if value.contains(['\n', '\r']) {
        return Err(ConfigError::Invalid("A setting fits on one line".into()));
    }
    let invalid = |message: String| Err(ConfigError::Invalid(message));
    match kind {
        Kind::Toggle => match value.to_ascii_lowercase().as_str() {
            v @ ("true" | "false") => Ok(v.to_owned()),
            _ => invalid("Pick on or off".into()),
        },
        Kind::Number { integer, min, max } => {
            let number = if *integer {
                value.parse::<i64>().ok().map(|n| n as f64)
            } else {
                value.parse::<f64>().ok().filter(|n| n.is_finite())
            };
            let Some(number) = number else {
                return invalid(if *integer { "Enter a whole number" } else { "Enter a number" }.into());
            };
            match (min, max) {
                (Some(min), Some(max)) if number < *min || number > *max => {
                    invalid(format!("Enter a number from {min} to {max}"))
                }
                (Some(min), None) if number < *min => invalid(format!("Enter {min} or more")),
                (None, Some(max)) if number > *max => invalid(format!("Enter {max} or less")),
                _ => Ok(value.to_owned()),
            }
        }
        Kind::Choice { values, several } => {
            let picked: Vec<&str> = if *several {
                value.split(',').map(str::trim).filter(|v| !v.is_empty()).collect()
            } else {
                vec![value]
            };
            match picked.iter().find(|v| !values.iter().any(|x| x == *v)) {
                Some(v) => invalid(format!("“{v}” isn't one of the values this setting takes")),
                None if picked.is_empty() => invalid("Pick at least one value".into()),
                None => Ok(picked.join(", ")),
            }
        }
        Kind::Text => Ok(value.to_owned()),
    }
}

fn check_name(name: &str) -> Result<(), ConfigError> {
    let plain = !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && name.len() > 4
        && name.get(name.len() - 4..).is_some_and(|ext| ext.eq_ignore_ascii_case(".cfg"));
    if plain { Ok(()) } else { Err(ConfigError::BadName(name.to_owned())) }
}

fn path_of(game_dir: &Path, name: &str) -> Result<PathBuf, ConfigError> {
    check_name(name)?;
    Ok(game_dir.join(FOLDER).join(name))
}

fn read_text(path: &Path) -> Result<String, ConfigError> {
    let io_error = |e: io::Error| match e.kind() {
        io::ErrorKind::NotFound => ConfigError::NotFound,
        _ => ConfigError::Io(e),
    };
    if fs::metadata(path).map_err(io_error)?.len() > MAX_SIZE {
        return Err(ConfigError::Io(io::Error::new(io::ErrorKind::InvalidData, "file too big")));
    }
    fs::read_to_string(path).map_err(io_error)
}

/// Written next to it, then moved over it: the plugin never reads half a
/// file.
fn write(path: &Path, text: &str) -> Result<(), ConfigError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".unalia-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, text)
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            ConfigError::Io(e)
        })
}

/// The file line by line, as it was written.
struct Lines {
    lines: Vec<String>,
    crlf: bool,
    bom: bool,
    /// Ends with a line break.
    final_break: bool,
}

impl Lines {
    fn to_text(&self) -> String {
        let mut text = String::from(if self.bom { "\u{feff}" } else { "" });
        text.push_str(&self.lines.join(if self.crlf { "\r\n" } else { "\n" }));
        if self.final_break {
            text.push_str(if self.crlf { "\r\n" } else { "\n" });
        }
        text
    }
}

/// Comments read above the next setting.
#[derive(Default)]
struct Pending {
    description: Vec<String>,
    type_name: Option<String>,
    default: Option<String>,
    values: Option<Vec<String>>,
    range: Option<(Option<f64>, Option<f64>)>,
    several: bool,
}

impl Pending {
    fn kind(&self, value: &str) -> Kind {
        if let Some(values) = &self.values {
            return Kind::Choice {
                values: values.clone(),
                several: self.several,
            };
        }
        let (min, max) = self.range.unwrap_or_default();
        match self.type_name.as_deref() {
            Some("Boolean") if matches!(value.to_ascii_lowercase().as_str(), "true" | "false") => Kind::Toggle,
            Some("SByte" | "Byte" | "Int16" | "UInt16" | "Int32" | "UInt32" | "Int64" | "UInt64") => Kind::Number {
                integer: true,
                min,
                max,
            },
            Some("Single" | "Double" | "Decimal") => Kind::Number {
                integer: false,
                min,
                max,
            },
            _ => Kind::Text,
        }
    }
}

fn parse(name: String, text: &str) -> (Config, Lines) {
    let bom = text.starts_with('\u{feff}');
    let text = text.trim_start_matches('\u{feff}');
    let file = Lines {
        lines: text.lines().map(str::to_owned).collect(),
        crlf: text.contains("\r\n"),
        bom,
        final_break: text.ends_with('\n'),
    };
    let mut config = Config {
        file: ConfigFile {
            name,
            plugin: None,
            version: None,
        },
        sections: Vec::new(),
    };
    let mut pending = Pending::default();
    for (at, line) in file.lines.iter().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            pending = Pending::default();
        } else if let Some(about) = line.strip_prefix("## Settings file was created by plugin ") {
            // "Cool Mod v1.2.0": the version is the last word.
            match about.rsplit_once(" v") {
                Some((plugin, version)) => {
                    config.file.plugin = Some(plugin.trim().to_owned());
                    config.file.version = Some(version.trim().to_owned());
                }
                None => config.file.plugin = Some(about.trim().to_owned()),
            }
        } else if let Some(text) = line.strip_prefix("##") {
            if !text.trim_start().starts_with("Plugin GUID:") {
                pending.description.push(text.trim().to_owned());
            }
        } else if let Some(comment) = line.strip_prefix('#') {
            read_comment(comment.trim(), &mut pending);
        } else if let Some(section) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            config.sections.push(Section {
                name: section.trim().to_owned(),
                settings: Vec::new(),
            });
            pending = Pending::default();
        } else if let Some((key, value)) = line.split_once('=')
            && let Some(section) = config.sections.last_mut()
        {
            let value = value.trim().to_owned();
            let pending = std::mem::take(&mut pending);
            section.settings.push(Setting {
                key: key.trim().to_owned(),
                kind: pending.kind(&value),
                value,
                description: pending.description.join("\n").trim().to_owned(),
                default: pending.default,
                line: at,
            });
        }
    }
    config.sections.retain(|s| !s.settings.is_empty());
    (config, file)
}

fn read_comment(comment: &str, pending: &mut Pending) {
    if let Some(type_name) = comment.strip_prefix("Setting type:") {
        pending.type_name = Some(type_name.trim().to_owned());
    } else if let Some(default) = comment.strip_prefix("Default value:") {
        pending.default = Some(default.trim().to_owned());
    } else if let Some(values) = comment.strip_prefix("Acceptable values:") {
        pending.values = Some(
            values
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .collect(),
        );
    } else if let Some(range) = comment.strip_prefix("Acceptable value range:") {
        // "From 0.5 to 3"
        let mut words = range.split_whitespace();
        let bound = |word: Option<&str>| word.and_then(|w| w.parse::<f64>().ok());
        let min = words.next().filter(|w| w.eq_ignore_ascii_case("from")).and_then(|_| bound(words.next()));
        let max = words.next().filter(|w| w.eq_ignore_ascii_case("to")).and_then(|_| bound(words.next()));
        pending.range = Some((min, max));
    } else if comment.starts_with("Multiple values can be set at the same time") {
        pending.several = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_in_the_config_folder() {
        assert!(check_name("com.author.cool.cfg").is_ok());
        assert!(check_name("BepInEx.CFG").is_ok());
        for bad in ["../BepInEx.cfg", "sub/a.cfg", "sub\\a.cfg", "C:a.cfg", ".cfg", "a.txt", ".hidden.cfg"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn values_are_checked_against_their_kind() {
        let number = Kind::Number {
            integer: false,
            min: Some(0.5),
            max: Some(3.0),
        };
        assert_eq!(checked(&number, " 2.5 ").unwrap(), "2.5");
        assert!(checked(&number, "4").is_err());
        assert!(checked(&number, "NaN").is_err());
        let whole = Kind::Number {
            integer: true,
            min: None,
            max: None,
        };
        assert!(checked(&whole, "1.5").is_err());
        assert_eq!(checked(&Kind::Toggle, "TRUE").unwrap(), "true");
        assert!(checked(&Kind::Toggle, "yes").is_err());
        let flags = Kind::Choice {
            values: vec!["Debug".into(), "Warning".into(), "Error".into()],
            several: true,
        };
        assert_eq!(checked(&flags, "Debug,Error").unwrap(), "Debug, Error");
        assert!(checked(&flags, "Debug, Loud").is_err());
        assert!(checked(&Kind::Text, "a\nb").is_err());
    }
}
