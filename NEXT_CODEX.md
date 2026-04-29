# NEXT_CODEX

このファイルは、次回 Codex に最初に読ませるための引き継ぎメモです。

## 現在の状態

`cmdnote` は Rust 製 TUI アプリとして一通り動作する状態です。

実装済み:

- 3ペイン UI
- TOML 読み書き
- 検索
- `a` による add
- `e` による edit
- `d` による delete
- `Enter` で `stdout` 返却
- プレースホルダ簡易入力
- `y` による clipboard copy
- `cmdnote shell-init zsh|bash` による shell integration
- `cmdnote insert` による実験的な入力欄挿入モード
- `assets/sample_commands.toml` の実用サンプル拡張

確認済み:

- `cargo fmt`
- `cargo test`
- `cargo clippy --all-targets --all-features`
- `cargo build`

## 重要な前提

- 通常モード:
  - `cmdnote`
  - 選択したコマンドを `stdout` に返す
- 入力欄へ入れたい場合:
  - `cmdnote shell-init zsh`
  - または `cmdnote shell-init bash`
- 配布向けの正式ルートは `stdout + shell integration`
- `insert` は端末への入力注入を使うため、環境依存のある experimental 扱い

## まず読むファイル

優先順:

1. `README.md`
2. `src/main.rs`
3. `src/app.rs`
4. `src/form.rs`
5. `src/store.rs`
6. `src/ui.rs`

## 次にやるべきこと

優先度高:

1. 実用的なコマンドを `commands.toml` に追加する
2. macOS と Kali Linux の実機で `shell-init` の利用感を確認する
3. 初回セットアップ導線を README と install 手順に整理する

優先度中:

1. 登録済みコマンドのサンプルをさらに増やす
2. edit/add フォームの入力体験を改善する
3. placeholder 入力 UI を少し見やすくする

優先度低:

1. 並び順切り替え
2. お気に入り切り替えショートカット
3. packaging / install 手順の整理

## 直近のおすすめタスク

次回はまずこれをやるのが自然です。

- `~/.config/cmdnote/commands.toml` に実用コマンドを追加する
- カテゴリ案:
  - `network`
  - `web`
  - `tls`
  - `local`
  - `forensics`
  - `recon`

## 開発コマンド

```bash
cargo fmt
cargo test
cargo clippy --all-targets --all-features
cargo build
```

サンプル設定で stdout モード確認:

```bash
CMDNOTE_CONFIG=assets/sample_commands.toml cargo run
```

サンプル設定で zsh integration 出力確認:

```bash
CMDNOTE_CONFIG=assets/sample_commands.toml cargo run -- shell-init zsh
```

サンプル設定で bash integration 出力確認:

```bash
CMDNOTE_CONFIG=assets/sample_commands.toml cargo run -- shell-init bash
```

## 次回 Codex への依頼文の例

```text
まず NEXT_CODEX.md と README.md を読んでください。
そのうえで commands.toml の実用コマンドをカテゴリ別に追加してください。
network / web / tls / local / forensics / recon を中心に、説明・memo・tags 付きで整備してください。
```

## 注意

- このリポジトリでは、`cmdnote` 本体は `stdout` を返すツールとして扱います
- 入力欄へ入れたい用途では `shell-init` を正式ルートとして使ってください
- `insert` は experimental で、OS / terminal 制約に左右されます
