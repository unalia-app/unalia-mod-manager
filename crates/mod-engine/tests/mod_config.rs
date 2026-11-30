//! Tests of the settings editor on the fake BepInEx game of `fixtures/bepinex`.

use std::fs;
use std::path::Path;

use mod_engine::mod_config::{self, ConfigError, Kind};

/// Copies `fixtures/bepinex` into a temporary game folder.
fn game() -> tempfile::TempDir {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bepinex");
    let dir = tempfile::tempdir().unwrap();
    copy(&fixture, dir.path());
    dir
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn text(game: &Path, name: &str) -> String {
    fs::read_to_string(game.join(mod_config::FOLDER).join(name)).unwrap()
}

#[test]
fn lists_the_settings_files_by_plugin() {
    let game = game();
    let files = mod_config::list(game.path()).unwrap();
    let labels: Vec<&str> = files.iter().map(mod_config::label).collect();
    // Not the readme, nor the files of a subfolder.
    assert_eq!(labels, ["BepInEx", "Cool Mod"]);
    assert_eq!(files[1].name, "com.author.cool.cfg");
    assert_eq!(files[1].version.as_deref(), Some("1.2.0"));
}

#[test]
fn no_config_folder_yet_means_no_file() {
    let game = tempfile::tempdir().unwrap();
    assert!(mod_config::list(game.path()).unwrap().is_empty());
}

#[test]
fn reads_each_setting_with_its_field() {
    let game = game();
    let config = mod_config::read(game.path(), "com.author.cool.cfg").unwrap();
    let names: Vec<&str> = config.sections.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["General", "Keys"]);

    let general = &config.sections[0].settings;
    assert_eq!(general[0].key, "Speed");
    assert_eq!(general[0].description, "Speed of the player.");
    assert_eq!(general[0].default.as_deref(), Some("1"));
    assert_eq!(
        general[0].kind,
        Kind::Number {
            integer: false,
            min: Some(0.5),
            max: Some(3.0)
        }
    );
    assert_eq!(
        general[1].kind,
        Kind::Number {
            integer: true,
            min: None,
            max: None
        }
    );
    assert_eq!(
        general[2].kind,
        Kind::Choice {
            values: vec!["Easy".into(), "Normal".into(), "Hard".into()],
            several: false
        }
    );

    let keys = &config.sections[1].settings;
    assert_eq!(keys[0].key, "Open menu");
    assert_eq!(keys[0].kind, Kind::Text);
    // Only the first `=` separates the key from its value.
    assert_eq!(keys[1].value, "Hello = world");

    let loader = mod_config::read(game.path(), "BepInEx.cfg").unwrap();
    let console = &loader.sections[1].settings;
    assert_eq!(console[0].kind, Kind::Toggle);
    assert!(matches!(&console[1].kind, Kind::Choice { several: true, values } if values.len() == 8));
    assert!(loader.sections[0].settings[0].description.contains('\n'));
}

#[test]
fn a_change_rewrites_only_the_value_line() {
    let game = game();
    let before = text(game.path(), "com.author.cool.cfg");
    let setting = mod_config::set(game.path(), "com.author.cool.cfg", "General", "Speed", " 2.5 ").unwrap();
    assert_eq!(setting.value, "2.5");
    // Line endings and everything else as the plugin wrote them.
    assert_eq!(
        text(game.path(), "com.author.cool.cfg"),
        before.replace("Speed = 1\r\n", "Speed = 2.5\r\n")
    );
    let read = mod_config::read(game.path(), "com.author.cool.cfg").unwrap();
    assert_eq!(read.sections[0].settings[0].value, "2.5");

    mod_config::set(game.path(), "com.author.cool.cfg", "Keys", "Open menu", "F2").unwrap();
    assert!(text(game.path(), "com.author.cool.cfg").contains("\r\nOpen menu = F2\r\n"));
}

#[test]
fn the_loader_file_keeps_its_bom() {
    let game = game();
    mod_config::set(game.path(), "BepInEx.cfg", "Logging.Console", "Enabled", "true").unwrap();
    mod_config::set(game.path(), "BepInEx.cfg", "Logging.Console", "LogLevels", "Error,Debug").unwrap();
    let after = text(game.path(), "BepInEx.cfg");
    assert!(after.starts_with('\u{feff}'));
    assert!(after.contains("\r\nEnabled = true\r\n"));
    assert!(after.contains("\r\nLogLevels = Error, Debug\r\n"));
    assert!(after.ends_with("\r\n"));
}

#[test]
fn a_wrong_value_leaves_the_file_alone() {
    let game = game();
    let before = text(game.path(), "com.author.cool.cfg");
    for (section, key, value) in [
        ("General", "Speed", "9"),
        ("General", "Lives", "two"),
        ("General", "Difficulty", "Nightmare"),
        ("Keys", "Greeting", "two\nlines"),
    ] {
        let error = mod_config::set(game.path(), "com.author.cool.cfg", section, key, value).unwrap_err();
        assert!(matches!(error, ConfigError::Invalid(_)), "{key}: {error}");
    }
    assert!(matches!(
        mod_config::set(game.path(), "com.author.cool.cfg", "General", "Gone", "1"),
        Err(ConfigError::UnknownSetting)
    ));
    assert_eq!(text(game.path(), "com.author.cool.cfg"), before);
}

#[test]
fn only_files_of_the_config_folder() {
    let game = game();
    fs::write(game.path().join("outside.cfg"), "[General]\nA = 1\n").unwrap();
    assert!(matches!(
        mod_config::read(game.path(), "../../outside.cfg"),
        Err(ConfigError::BadName(_))
    ));
    assert!(matches!(
        mod_config::set(game.path(), "..\\..\\outside.cfg", "General", "A", "2"),
        Err(ConfigError::BadName(_))
    ));
    assert!(matches!(
        mod_config::read(game.path(), "gone.cfg"),
        Err(ConfigError::NotFound)
    ));
}
