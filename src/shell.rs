use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Zsh,
    Bash,
}

impl ShellKind {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "zsh" => Ok(Self::Zsh),
            "bash" => Ok(Self::Bash),
            _ => bail!("未対応の shell です: {value}。zsh または bash を指定してください"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStatus {
    Added,
    Updated,
    Unchanged,
}

pub struct InstalledShellInit {
    pub rc_path: PathBuf,
    pub status: InstallStatus,
}

pub fn render_shell_init(
    shell: ShellKind,
    executable: &Path,
    config_path: Option<&Path>,
) -> String {
    let executable = shell_quote(executable.to_string_lossy().as_ref());
    let command = if let Some(config_path) = config_path {
        let config_path = shell_quote(config_path.to_string_lossy().as_ref());
        format!("CMDNOTE_CONFIG={config_path} {executable}")
    } else {
        executable
    };

    match shell {
        ShellKind::Zsh => format!(
            r#"# cmdnote shell integration for zsh
cmdinsert() {{
  local selected
  selected="$({command} </dev/tty)" || return
  [[ -n "$selected" ]] || return
  LBUFFER+="$selected"
  zle reset-prompt
}}
zle -N cmdinsert
bindkey '^g' cmdinsert
"#
        ),
        ShellKind::Bash => format!(
            r#"# cmdnote shell integration for bash
cmdinsert() {{
  local selected
  selected="$({command} </dev/tty)" || return
  READLINE_LINE="${{READLINE_LINE:0:$READLINE_POINT}}${{selected}}${{READLINE_LINE:$READLINE_POINT}}"
  READLINE_POINT=$((READLINE_POINT + ${{#selected}}))
}}
bind -x '"\C-g":cmdinsert'
"#
        ),
    }
}

pub fn install_shell_init(
    shell: ShellKind,
    executable: &Path,
    config_path: Option<&Path>,
) -> Result<InstalledShellInit> {
    let rc_path = shell_rc_path(shell)?;
    let block = render_shell_install_block(shell, executable, config_path);
    let content = match fs::read_to_string(&rc_path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(error).with_context(|| {
                format!(
                    "shell 設定ファイルを読み込めませんでした: {}",
                    rc_path.display()
                )
            });
        }
    };

    let (next_content, status) = upsert_install_block(&content, &block);
    if status != InstallStatus::Unchanged {
        if let Some(parent) = rc_path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!(
                    "shell 設定ディレクトリを作成できませんでした: {}",
                    parent.display()
                )
            })?;
        }
        fs::write(&rc_path, next_content).with_context(|| {
            format!(
                "shell 設定ファイルを更新できませんでした: {}",
                rc_path.display()
            )
        })?;
    }

    Ok(InstalledShellInit { rc_path, status })
}

fn shell_rc_path(shell: ShellKind) -> Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .context("HOME が設定されていないため shell 設定ファイルの場所を解決できませんでした")?;

    Ok(PathBuf::from(home).join(match shell {
        ShellKind::Zsh => ".zshrc",
        ShellKind::Bash => ".bashrc",
    }))
}

fn render_shell_install_block(
    shell: ShellKind,
    executable: &Path,
    config_path: Option<&Path>,
) -> String {
    let command = if let Some(config_path) = config_path {
        format!(
            "source <(CMDNOTE_CONFIG={} {} shell-init {})",
            shell_quote(config_path.to_string_lossy().as_ref()),
            shell_quote(executable.to_string_lossy().as_ref()),
            shell_name(shell),
        )
    } else {
        format!(
            "source <({} shell-init {})",
            shell_quote(executable.to_string_lossy().as_ref()),
            shell_name(shell),
        )
    };

    format!("# >>> cmdnote shell integration >>>\n{command}\n# <<< cmdnote shell integration <<<\n")
}

fn upsert_install_block(current: &str, block: &str) -> (String, InstallStatus) {
    const START: &str = "# >>> cmdnote shell integration >>>";
    const END: &str = "# <<< cmdnote shell integration <<<";

    if let Some(start_index) = current.find(START) {
        if let Some(end_relative) = current[start_index..].find(END) {
            let end_index = start_index + end_relative + END.len();
            let trailing_newline = current[end_index..]
                .strip_prefix('\n')
                .map(|_| 1)
                .unwrap_or(0);
            let existing = &current[start_index..end_index + trailing_newline];
            if existing == block {
                return (current.to_string(), InstallStatus::Unchanged);
            }

            let mut next = String::new();
            next.push_str(&current[..start_index]);
            next.push_str(block);
            next.push_str(&current[end_index + trailing_newline..]);
            return (next, InstallStatus::Updated);
        }
    }

    let mut next = current.to_string();
    if !next.is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    next.push_str(block);
    (next, InstallStatus::Added)
}

pub fn help_text() -> &'static str {
    r#"cmdnote

Usage:
  cmdnote
  cmdnote init
  cmdnote init --force
  cmdnote install-shell zsh
  cmdnote install-shell bash
  cmdnote insert
  cmdnote shell-init zsh
  cmdnote shell-init bash
  cmdnote --help

Examples:
  cargo run
  cmdnote init
  cmdnote install-shell zsh
  selected="$(cmdnote)"
  cmdnote insert
  cargo run -- shell-init zsh
  ./target/debug/cmdnote shell-init bash

Notes:
  cmdnote の通常動作は stdout 返却です
  初回は `cmdnote init` でサンプル設定を作成できます
  `cmdnote install-shell zsh|bash` で ~/.zshrc / ~/.bashrc へ自動設定できます
  入力欄へ挿入したい場合は shell-init を推奨します
  insert は実験的な補助モードです
"#
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn shell_name(shell: ShellKind) -> &'static str {
    match shell {
        ShellKind::Zsh => "zsh",
        ShellKind::Bash => "bash",
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        InstallStatus, ShellKind, render_shell_init, render_shell_install_block,
        upsert_install_block,
    };

    #[test]
    fn render_shell_init_for_zsh_contains_widget() {
        let script = render_shell_init(ShellKind::Zsh, Path::new("/tmp/cmdnote"), None);
        assert!(script.contains("cmdinsert()"));
        assert!(script.contains("bindkey '^g' cmdinsert"));
        assert!(script.contains("LBUFFER+=\"$selected\""));
        assert!(script.contains("/tmp/cmdnote"));
        assert!(script.contains("</dev/tty"));
    }

    #[test]
    fn render_shell_init_for_bash_contains_bind() {
        let script = render_shell_init(ShellKind::Bash, Path::new("/tmp/cmdnote"), None);
        assert!(script.contains("bind -x"));
        assert!(script.contains("READLINE_LINE"));
        assert!(script.contains("</dev/tty"));
    }

    #[test]
    fn render_shell_init_includes_config_path_when_present() {
        let script = render_shell_init(
            ShellKind::Zsh,
            Path::new("/tmp/cmdnote"),
            Some(Path::new("/tmp/commands.toml")),
        );
        assert!(script.contains("CMDNOTE_CONFIG='/tmp/commands.toml'"));
    }

    #[test]
    fn render_shell_install_block_uses_absolute_command() {
        let block = render_shell_install_block(ShellKind::Zsh, Path::new("/tmp/cmdnote"), None);
        assert!(block.contains("source <('/tmp/cmdnote' shell-init zsh)"));
    }

    #[test]
    fn upsert_install_block_adds_when_missing() {
        let block = "# >>> cmdnote shell integration >>>\nsource <('/tmp/cmdnote' shell-init zsh)\n# <<< cmdnote shell integration <<<\n";
        let (next, status) = upsert_install_block("", block);
        assert_eq!(status, InstallStatus::Added);
        assert_eq!(next, block);
    }

    #[test]
    fn upsert_install_block_updates_existing_block() {
        let current = "export FOO=1\n# >>> cmdnote shell integration >>>\nold\n# <<< cmdnote shell integration <<<\n";
        let block =
            "# >>> cmdnote shell integration >>>\nnew\n# <<< cmdnote shell integration <<<\n";
        let (next, status) = upsert_install_block(current, block);
        assert_eq!(status, InstallStatus::Updated);
        assert!(next.contains("export FOO=1"));
        assert!(next.contains("\nnew\n"));
    }

    #[test]
    fn upsert_install_block_detects_unchanged_block() {
        let block = "# >>> cmdnote shell integration >>>\nsource <('/tmp/cmdnote' shell-init zsh)\n# <<< cmdnote shell integration <<<\n";
        let (next, status) = upsert_install_block(block, block);
        assert_eq!(status, InstallStatus::Unchanged);
        assert_eq!(next, block);
    }
}
