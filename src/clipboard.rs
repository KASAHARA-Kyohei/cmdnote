use anyhow::{Context, Result};

pub fn copy_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard =
        arboard::Clipboard::new().context("クリップボードを初期化できませんでした")?;
    clipboard
        .set_text(text.to_string())
        .context("クリップボードへのコピーに失敗しました")?;
    Ok(())
}
