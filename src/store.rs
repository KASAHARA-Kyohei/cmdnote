use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use crate::model::CommandFile;

const CONFIG_OVERRIDE_ENV: &str = "CMDNOTE_CONFIG";
#[cfg(test)]
const SAMPLE_FILE_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/sample_commands.toml");
const EMBEDDED_SAMPLE_COMMANDS: &str = include_str!("../assets/sample_commands.toml");

pub struct LoadedCommandFile {
    pub path: PathBuf,
    pub file: CommandFile,
    pub status_message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitStatus {
    Created,
    Overwritten,
    SkippedExisting,
}

pub struct InitializedCommandFile {
    pub path: PathBuf,
    pub status: InitStatus,
}

pub fn load_default_command_file() -> Result<LoadedCommandFile> {
    let path = resolve_config_path()?;

    if !path.exists() {
        return Ok(LoadedCommandFile {
            path,
            file: CommandFile::default(),
            status_message: Some(format!(
                "設定ファイルはまだありません。`cmdnote init` でサンプルを作成するか、a でコマンドを追加すると保存時に作成します。"
            )),
        });
    }

    let file = load_command_file(&path)?;
    Ok(LoadedCommandFile {
        path,
        file,
        status_message: None,
    })
}

pub fn resolve_config_path() -> Result<PathBuf> {
    if let Some(path) = env::var_os(CONFIG_OVERRIDE_ENV) {
        return Ok(PathBuf::from(path));
    }

    let home = env::var_os("HOME")
        .context("HOME が設定されていないため設定ファイルの場所を解決できませんでした")?;

    Ok(PathBuf::from(home).join(".config/cmdnote/commands.toml"))
}

pub fn load_command_file(path: &Path) -> Result<CommandFile> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("設定ファイルを読み込めませんでした: {}", path.display()))?;

    toml::from_str(&content)
        .with_context(|| format!("TOML の解析に失敗しました: {}", path.display()))
}

pub fn init_default_command_file(force: bool) -> Result<InitializedCommandFile> {
    let path = resolve_config_path()?;
    initialize_command_file(&path, force)
}

#[allow(dead_code)]
pub fn save_command_file(path: &Path, file: &CommandFile) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "設定ディレクトリを作成できませんでした: {}",
                parent.display()
            )
        })?;
    }

    let content = toml::to_string_pretty(file).context("TOML のシリアライズに失敗しました")?;
    let temp_path = temporary_save_path(path);

    fs::write(&temp_path, content).with_context(|| {
        format!(
            "一時ファイルを保存できませんでした: {}",
            temp_path.display()
        )
    })?;

    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(error)
            .with_context(|| format!("設定ファイルを保存できませんでした: {}", path.display()));
    }

    Ok(())
}

fn initialize_command_file(path: &Path, force: bool) -> Result<InitializedCommandFile> {
    if path.exists() && !force {
        return Ok(InitializedCommandFile {
            path: path.to_path_buf(),
            status: InitStatus::SkippedExisting,
        });
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| {
            format!(
                "設定ディレクトリを作成できませんでした: {}",
                parent.display()
            )
        })?;
    }

    let status = if path.exists() {
        InitStatus::Overwritten
    } else {
        InitStatus::Created
    };

    let temp_path = temporary_save_path(path);
    fs::write(&temp_path, EMBEDDED_SAMPLE_COMMANDS).with_context(|| {
        format!(
            "初期設定の一時ファイルを保存できませんでした: {}",
            temp_path.display()
        )
    })?;

    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(error).with_context(|| {
            format!("初期設定ファイルを作成できませんでした: {}", path.display())
        });
    }

    Ok(InitializedCommandFile {
        path: path.to_path_buf(),
        status,
    })
}

fn temporary_save_path(path: &Path) -> PathBuf {
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("commands.toml");
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);

    path.with_file_name(format!(".{filename}.tmp-{}-{timestamp}", process::id()))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use super::{
        InitStatus, SAMPLE_FILE_PATH, initialize_command_file, load_command_file, save_command_file,
    };
    use crate::model::{CommandFile, CommandItem};

    fn test_path(name: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!(
            "cmdnote-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0)
        ));
        base.join(name)
    }

    #[test]
    fn save_command_file_creates_parent_and_round_trips() {
        let path = test_path("nested/commands.toml");
        let file = CommandFile {
            version: 1,
            commands: vec![CommandItem {
                id: "id".to_string(),
                category: "network".to_string(),
                title: "title".to_string(),
                command: "command".to_string(),
                description: String::new(),
                memo: String::new(),
                tags: vec!["tag".to_string()],
                favorite: false,
            }],
        };

        save_command_file(&path, &file).expect("should save file");
        let loaded = load_command_file(&path).expect("should load file");
        assert_eq!(loaded.commands.len(), 1);
        assert_eq!(loaded.commands[0].id, "id");

        if let Some(parent) = path.parent().and_then(|value| value.parent()) {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn sample_commands_toml_is_valid_and_has_expected_categories() {
        let file = load_command_file(Path::new(SAMPLE_FILE_PATH)).expect("should load sample TOML");
        let categories = file
            .commands
            .iter()
            .map(|item| item.category.as_str())
            .collect::<BTreeSet<_>>();

        assert!(
            !file.commands.is_empty(),
            "sample commands should not be empty"
        );
        assert!(categories.contains("network"));
        assert!(categories.contains("web"));
        assert!(categories.contains("tls"));
        assert!(categories.contains("local"));
        assert!(categories.contains("forensics"));
        assert!(categories.contains("recon"));
    }

    #[test]
    fn initialize_command_file_creates_sample() {
        let path = test_path("init/commands.toml");

        let initialized = initialize_command_file(&path, false).expect("should initialize file");
        let loaded = load_command_file(&path).expect("should load initialized file");

        assert_eq!(initialized.status, InitStatus::Created);
        assert_eq!(initialized.path, path);
        assert!(!loaded.commands.is_empty());

        if let Some(parent) = path.parent().and_then(|value| value.parent()) {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn initialize_command_file_skips_existing_without_force() {
        let path = test_path("init-existing/commands.toml");
        fs::create_dir_all(path.parent().expect("parent")).expect("should create parent");
        fs::write(&path, "version = 1\ncommands = []\n").expect("should write existing file");

        let initialized =
            initialize_command_file(&path, false).expect("should not overwrite existing file");
        let content = fs::read_to_string(&path).expect("should read existing file");

        assert_eq!(initialized.status, InitStatus::SkippedExisting);
        assert_eq!(content, "version = 1\ncommands = []\n");

        if let Some(parent) = path.parent().and_then(|value| value.parent()) {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn initialize_command_file_force_overwrites_existing() {
        let path = test_path("init-force/commands.toml");
        fs::create_dir_all(path.parent().expect("parent")).expect("should create parent");
        fs::write(&path, "version = 1\ncommands = []\n").expect("should write existing file");

        let initialized =
            initialize_command_file(&path, true).expect("should overwrite existing file");
        let loaded = load_command_file(&path).expect("should load overwritten file");

        assert_eq!(initialized.status, InitStatus::Overwritten);
        assert!(!loaded.commands.is_empty());

        if let Some(parent) = path.parent().and_then(|value| value.parent()) {
            let _ = fs::remove_dir_all(parent);
        }
    }
}
