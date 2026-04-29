# Zenn Memo

## 仮タイトル案

- Rust で TUI コマンドランチャー `cmdnote` を作った
- `stdout + shell integration` で安全に使う TUI コマンドノート
- ratatui で作る、コマンド管理用 TUI と zsh 連携

## この記事で伝えたいこと

- セキュリティ系コマンドや CLI コマンドをカテゴリ管理できる TUI を Rust で作った
- 「選んだコマンドを入力欄へ入れたい」要求は、アプリ単体で無理にやるより `stdout + shell` の方が安全でシンプル
- `ratatui + crossterm + TOML` で MVP は十分作れる

## 想定読者

- CLI ツールを自作したい人
- Rust で TUI を作りたい人
- zsh や bash と連携する小さなユーティリティを作りたい人

## 先に結論

- 通常利用では `cmdnote` と `~/.config/cmdnote/commands.toml` に固定して使う
- `cmdnote` 本体は選択結果を `stdout` に返す
- 入力欄への挿入は `shell-init` で生成する zsh / bash の関数に任せる
- `cmdnote install-shell zsh|bash` を用意して、`.zshrc` / `.bashrc` 追記は自動化する
- `TIOCSTI` を使う `insert` モードは experimental 扱いにする

## 問題設定

- セキュリティ調査や日常作業で、よく使うコマンドを毎回思い出すのが面倒
- コマンド本体だけでなく、説明やメモも一緒に見たい
- 最終的には、選んだコマンドをそのままシェル入力欄へ持っていきたい

## 今回の構成

- Rust
- `ratatui`
- `crossterm`
- `serde`
- `toml`
- `anyhow`
- `arboard`

## データ構造メモ

- 保存先: `~/.config/cmdnote/commands.toml`
- `version`
- `commands: Vec<CommandItem>`
- `CommandItem`
  - `id`
  - `category`
  - `title`
  - `command`
  - `description`
  - `memo`
  - `tags`
  - `favorite`

## UI 構成

- 左: categories
- 中: commands
- 右: details
- add/edit はモーダルフォーム
- placeholder があれば簡易入力フォームを出す

## 実装で大事だった判断

### 1. 保存責務を `store.rs` に寄せる

- いまは読むのが中心でも、将来の add/edit/delete 保存を見据えて責務を分離した
- 保存は一時ファイルに書いてから rename している

### 2. 検索は表示責務から分離する

- `filter.rs` に寄せた
- 検索対象は `title`, `command`, `description`, `memo`, `tags`, `category`

### 3. 入力欄挿入は shell 側に任せる

- 子プロセスから親シェルの入力欄を直接触るのは不安定
- `TIOCSTI` は環境依存で、配布用途の正式ルートにしづらい
- そのため、`cmdnote` は `stdout` を返し、zsh / bash の公式な仕組みで入力欄へ入れる

### 4. `source` は必要だが、ユーザーに意識させない

- 親シェルの入力欄を書き換えるには、zsh / bash 側で関数を読み込む必要がある
- そのため内部的には `source <(... shell-init ...)>` が必要
- ただし UX としては `cmdnote install-shell zsh|bash` を用意して、ユーザーは rc ファイル編集を意識しなくてよいようにする

### 5. 通常利用と開発用の導線は分ける

- 通常利用では `cmdnote` と `~/.config/cmdnote/commands.toml` だけを見せる
- `cargo run` や `CMDNOTE_CONFIG` は開発者向けの説明へ隔離する
- これを混ぜると「どっちの設定を読んでいるのか」がわかりづらくなる

## セットアップ手順案

### zsh

```zsh
cargo install --git <repo-url>
# または cargo install --path .
cmdnote init
cmdnote install-shell zsh
exec zsh
```

公開時は `<repo-url>` を実際の GitHub URL に置き換える。
`cmdnote` が見つからない場合は `~/.cargo/bin` に PATH が通っているか確認する。

以後は `Ctrl-g` で起動し、選択して `Enter` で入力欄へ入る。

### bash

```bash
cargo install --git <repo-url>
# または cargo install --path .
cmdnote init
cmdnote install-shell bash
exec bash
```

## なぜ `cmdnote` 実行だけでは駄目なのか

- `cmdnote` 単体で TUI を開くこと自体は簡単
- ただし終了後に「いま表示している親シェルの入力欄」へ安全に文字列を戻すのは難しい
- だから正式ルートは `stdout + shell integration`
- ここを無理にアプリ単体で完結させようとすると、環境依存の強い方法に寄りやすい

## zsh 連携の例

```zsh
cmdinsert() {
  local selected
  selected="$(cmdnote </dev/tty)" || return
  [[ -n "$selected" ]] || return
  LBUFFER+="$selected"
  zle reset-prompt
}
zle -N cmdinsert
bindkey '^g' cmdinsert
```

## bash 連携の例

```bash
cmdinsert() {
  local selected
  selected="$(cmdnote </dev/tty)" || return
  READLINE_LINE="${READLINE_LINE:0:$READLINE_POINT}${selected}${READLINE_LINE:$READLINE_POINT}"
  READLINE_POINT=$((READLINE_POINT + ${#selected}))
}
bind -x '"\C-g":cmdinsert'
```

## 書くとよさそうな実装ポイント

- 3ペイン UI の状態管理
- add/edit/delete フォーム
- TOML の読み書き
- placeholder の扱い
- clipboard copy
- shell integration の設計判断

## 記事の流れ案

1. 何を作ったか
2. なぜ作ったか
3. アーキテクチャとファイル構成
4. TUI 実装の要点
5. shell integration をどう考えたか
6. 今後の拡張

## 今後の拡張候補

- お気に入りトグルのショートカット
- ソート切り替え
- placeholder 入力 UI 改善
- 実用サンプルの追加
- キーバインドのカスタマイズ

## スクリーンショット候補

- 3ペインの一覧画面
- add フォーム
- placeholder フォーム
- zsh 連携で入力欄に入った状態
