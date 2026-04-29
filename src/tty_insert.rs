use std::fs::OpenOptions;
use std::io::{self, IsTerminal};
use std::os::fd::AsRawFd;

use anyhow::{Context, Result, bail};

pub fn insert_into_terminal_input(text: &str) -> Result<()> {
    if text.is_empty() {
        return Ok(());
    }

    let stdin = io::stdin();
    if stdin.is_terminal() && inject_bytes(stdin.as_raw_fd(), text).is_ok() {
        return Ok(());
    }

    let stderr = io::stderr();
    if stderr.is_terminal() && inject_bytes(stderr.as_raw_fd(), text).is_ok() {
        return Ok(());
    }

    let stdout = io::stdout();
    if stdout.is_terminal() && inject_bytes(stdout.as_raw_fd(), text).is_ok() {
        return Ok(());
    }

    let tty = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .context("端末入力欄へ挿入するための TTY を開けませんでした")?;
    inject_bytes(tty.as_raw_fd(), text)
}

fn inject_bytes(fd: std::os::fd::RawFd, text: &str) -> Result<()> {
    for byte in text.as_bytes() {
        let mut current = *byte as libc::c_char;
        let result = unsafe { libc::ioctl(fd, libc::TIOCSTI, &mut current) };
        if result == -1 {
            bail!(
                "TTY への入力注入に失敗しました。環境が TIOCSTI を許可していない可能性があります。\
                 代替として `cmdnote` の stdout モードや `cmdnote shell-init zsh|bash` を使ってください"
            );
        }
    }

    Ok(())
}
