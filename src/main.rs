mod app;
mod clipboard;
mod event;
mod filter;
mod form;
mod model;
mod shell;
mod store;
mod tty_insert;
mod ui;
mod validate;

use std::fs::OpenOptions;
use std::io::IsTerminal;
use std::io::{self, Write};
use std::time::Duration;

use anyhow::{Context, Result};
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::app::App;
use crate::event::{Event, EventHandler};
use crate::shell::{InstallStatus, ShellKind};
use crate::store::InitStatus;

type TerminalWriter = Box<dyn Write>;

fn main() {
    if let Err(error) = run() {
        eprintln!("cmdnote: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    match parse_cli_args()? {
        CliCommand::Run(output_mode) => run_tui(output_mode),
        CliCommand::Init { force } => run_init(force),
        CliCommand::InstallShell(shell) => run_install_shell(shell),
        CliCommand::ShellInit(shell) => {
            let executable =
                std::env::current_exe().context("実行ファイルのパスを取得できませんでした")?;
            let config_path = std::env::var_os("CMDNOTE_CONFIG").map(std::path::PathBuf::from);
            print!(
                "{}",
                shell::render_shell_init(shell, &executable, config_path.as_deref())
            );
            io::stdout()
                .flush()
                .context("shell integration の出力に失敗しました")?;
            Ok(())
        }
        CliCommand::Help => {
            print!("{}", shell::help_text());
            io::stdout().flush().context("ヘルプの出力に失敗しました")?;
            Ok(())
        }
    }
}

fn run_init(force: bool) -> Result<()> {
    let initialized = store::init_default_command_file(force)?;
    match initialized.status {
        InitStatus::Created => {
            println!("初期設定を作成しました: {}", initialized.path.display());
        }
        InitStatus::Overwritten => {
            println!("初期設定を上書きしました: {}", initialized.path.display());
        }
        InitStatus::SkippedExisting => {
            println!(
                "設定ファイルは既に存在します: {}\n上書きする場合は `cmdnote init --force` を使ってください。",
                initialized.path.display()
            );
        }
    }
    io::stdout()
        .flush()
        .context("init 結果の出力に失敗しました")?;
    Ok(())
}

fn run_install_shell(shell: ShellKind) -> Result<()> {
    let executable = std::env::current_exe().context("実行ファイルのパスを取得できませんでした")?;
    let config_path = std::env::var_os("CMDNOTE_CONFIG").map(std::path::PathBuf::from);
    let installed = shell::install_shell_init(shell, &executable, config_path.as_deref())?;

    match installed.status {
        InstallStatus::Added => {
            println!(
                "shell 連携を追加しました: {}\n反映するには `exec {}` か新しいターミナルを開いてください。",
                installed.rc_path.display(),
                shell_name(shell),
            );
        }
        InstallStatus::Updated => {
            println!(
                "shell 連携を更新しました: {}\n反映するには `exec {}` か新しいターミナルを開いてください。",
                installed.rc_path.display(),
                shell_name(shell),
            );
        }
        InstallStatus::Unchanged => {
            println!(
                "shell 連携は既に設定済みです: {}\n必要なら `exec {}` で再読み込みできます。",
                installed.rc_path.display(),
                shell_name(shell),
            );
        }
    }

    io::stdout()
        .flush()
        .context("install-shell 結果の出力に失敗しました")?;
    Ok(())
}

fn run_tui(output_mode: OutputMode) -> Result<()> {
    let loaded = store::load_default_command_file()?;
    let mut app = App::new(loaded.file, loaded.path);
    if let Some(status_message) = loaded.status_message {
        app.set_status(status_message);
    }
    let mut terminal = init_terminal()?;
    let run_result = run_app(&mut terminal, &mut app);
    let restore_result = restore_terminal(&mut terminal);

    restore_result?;
    run_result?;

    if let Some(command) = app.selected_output() {
        match output_mode {
            OutputMode::Stdout => {
                println!("{command}");
                io::stdout()
                    .flush()
                    .context("標準出力への書き込みに失敗しました")?;
            }
            OutputMode::TtyInsert => {
                tty_insert::insert_into_terminal_input(command)?;
            }
        }
    }

    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OutputMode {
    Stdout,
    TtyInsert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CliCommand {
    Run(OutputMode),
    Init { force: bool },
    InstallShell(ShellKind),
    ShellInit(ShellKind),
    Help,
}

fn parse_cli_args() -> Result<CliCommand> {
    parse_cli_args_from(std::env::args().skip(1))
}

fn parse_cli_args_from(mut args: impl Iterator<Item = String>) -> Result<CliCommand> {
    match args.next().as_deref() {
        None => Ok(CliCommand::Run(OutputMode::Stdout)),
        Some("--help") | Some("-h") => Ok(CliCommand::Help),
        Some("init") => {
            let force = match args.next().as_deref() {
                None => false,
                Some("--force") => true,
                Some(other) => anyhow::bail!("init の未対応引数です: {other}"),
            };
            if args.next().is_some() {
                anyhow::bail!("init の引数が多すぎます");
            }
            Ok(CliCommand::Init { force })
        }
        Some("install-shell") => {
            let shell = args
                .next()
                .context("install-shell には zsh または bash を指定してください")?;
            if args.next().is_some() {
                anyhow::bail!("install-shell の引数が多すぎます");
            }
            Ok(CliCommand::InstallShell(ShellKind::parse(&shell)?))
        }
        Some("insert") => {
            if args.next().is_some() {
                anyhow::bail!("insert の引数が多すぎます");
            }
            Ok(CliCommand::Run(OutputMode::TtyInsert))
        }
        Some("shell-init") => {
            let shell = args
                .next()
                .context("shell-init には zsh または bash を指定してください")?;
            if args.next().is_some() {
                anyhow::bail!("shell-init の引数が多すぎます");
            }
            Ok(CliCommand::ShellInit(ShellKind::parse(&shell)?))
        }
        Some(other) => anyhow::bail!("未対応の引数です: {other}\n\n{}", shell::help_text()),
    }
}

fn shell_name(shell: ShellKind) -> &'static str {
    match shell {
        ShellKind::Zsh => "zsh",
        ShellKind::Bash => "bash",
    }
}

fn init_terminal() -> Result<Terminal<CrosstermBackend<TerminalWriter>>> {
    enable_raw_mode().context("raw mode を有効にできませんでした")?;
    let mut output = terminal_writer()?;
    execute!(output, EnterAlternateScreen, EnableBracketedPaste)
        .context("代替スクリーンに切り替えられませんでした")?;
    let backend = CrosstermBackend::new(output);
    Terminal::new(backend).context("ターミナルを初期化できませんでした")
}

fn terminal_writer() -> Result<TerminalWriter> {
    if let Ok(tty) = OpenOptions::new().read(true).write(true).open("/dev/tty") {
        return Ok(Box::new(tty));
    }

    let stderr = io::stderr();
    if stderr.is_terminal() {
        return Ok(Box::new(stderr));
    }

    anyhow::bail!(
        "対話用TTYを開けませんでした。通常の端末から実行するか、stderr が端末に接続された環境で起動してください"
    );
}

fn restore_terminal(terminal: &mut Terminal<CrosstermBackend<TerminalWriter>>) -> Result<()> {
    disable_raw_mode().context("raw mode を終了できませんでした")?;
    execute!(
        terminal.backend_mut(),
        DisableBracketedPaste,
        LeaveAlternateScreen
    )
    .context("代替スクリーンを終了できませんでした")?;
    terminal
        .show_cursor()
        .context("カーソルを再表示できませんでした")?;
    Ok(())
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<TerminalWriter>>, app: &mut App) -> Result<()> {
    let events = EventHandler::new(Duration::from_millis(200));

    while !app.should_quit() && app.selected_output().is_none() {
        terminal
            .draw(|frame| ui::draw(frame, app))
            .context("画面描画に失敗しました")?;

        match events.next()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key_event(key)?,
            Event::Paste(text) => app.handle_paste(&text),
            Event::Resize | Event::Tick => {}
            Event::Key(_) => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{CliCommand, OutputMode, parse_cli_args_from};
    use crate::shell::ShellKind;

    fn parse_args(args: &[&str]) -> CliCommand {
        parse_cli_args_from(args.iter().map(|value| value.to_string())).expect("should parse")
    }

    #[test]
    fn parse_cli_args_defaults_to_stdout_mode() {
        assert_eq!(parse_args(&[]), CliCommand::Run(OutputMode::Stdout));
    }

    #[test]
    fn parse_cli_args_supports_insert_mode() {
        assert_eq!(
            parse_args(&["insert"]),
            CliCommand::Run(OutputMode::TtyInsert)
        );
    }

    #[test]
    fn parse_cli_args_supports_init_mode() {
        assert_eq!(parse_args(&["init"]), CliCommand::Init { force: false });
        assert_eq!(
            parse_args(&["init", "--force"]),
            CliCommand::Init { force: true }
        );
    }

    #[test]
    fn parse_cli_args_supports_install_shell() {
        assert_eq!(
            parse_args(&["install-shell", "zsh"]),
            CliCommand::InstallShell(ShellKind::Zsh)
        );
    }

    #[test]
    fn parse_cli_args_supports_shell_init() {
        assert_eq!(
            parse_args(&["shell-init", "zsh"]),
            CliCommand::ShellInit(ShellKind::Zsh)
        );
    }
}
