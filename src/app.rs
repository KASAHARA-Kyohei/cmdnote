use std::path::PathBuf;

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::clipboard;
use crate::filter;
use crate::form::{
    CommandFormField, CommandFormMode, CommandFormState, DeleteConfirmState, PlaceholderFormState,
};
use crate::model::{AppState, CategoryFilter, CommandFile, FocusPane};
use crate::store;
use crate::validate;

const DEFAULT_STATUS: &str =
    "a:追加  e:編集  d:削除  Tab/h/l:ペイン  j/k:移動  /:検索  Enter:出力  y:コピー  q:終了";

pub struct App {
    state: AppState,
}

impl App {
    pub fn new(data: CommandFile, config_path: PathBuf) -> Self {
        let categories = filter::build_categories(&data.commands);
        let state = AppState {
            config_path,
            data,
            categories,
            selected_category_idx: 0,
            visible_command_indices: Vec::new(),
            selected_command_idx: 0,
            focus: FocusPane::Commands,
            search_query: String::new(),
            search_mode: false,
            command_form: None,
            placeholder_form: None,
            delete_confirm: None,
            details_scroll: 0,
            status_message: DEFAULT_STATUS.to_string(),
            should_quit: false,
            selected_output: None,
        };

        let mut app = Self { state };
        app.refresh_commands();
        app
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn should_quit(&self) -> bool {
        self.state.should_quit
    }

    pub fn selected_output(&self) -> Option<&str> {
        self.state.selected_output.as_deref()
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.state.set_status(message);
    }

    pub fn handle_key_event(&mut self, key: KeyEvent) -> Result<()> {
        if matches!(key.code, KeyCode::Char('c')) && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.state.should_quit = true;
            return Ok(());
        }

        if self.state.command_form.is_some() {
            return self.handle_command_form_key(key);
        }

        if self.state.placeholder_form.is_some() {
            self.handle_placeholder_form_key(key);
            return Ok(());
        }

        if self.state.delete_confirm.is_some() {
            return self.handle_delete_confirm_key(key);
        }

        if self.state.search_mode {
            self.handle_search_input(key);
            return Ok(());
        }

        match key.code {
            KeyCode::Char('q') => self.state.should_quit = true,
            KeyCode::Char('y') => self.copy_selected_command()?,
            KeyCode::Char('a') => self.open_add_form(),
            KeyCode::Char('e') => self.open_edit_form(),
            KeyCode::Char('d') => self.open_delete_confirm(),
            KeyCode::Char('/') => {
                self.state.search_mode = true;
                self.state
                    .set_status("検索モード: 文字入力 / Backspace / Enterで確定 / Escで終了");
            }
            KeyCode::Enter => self.output_selected_command(),
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => {
                self.state.focus = self.state.focus.next();
                self.state.set_status(DEFAULT_STATUS);
            }
            KeyCode::BackTab | KeyCode::Left => {
                self.state.focus = self.state.focus.previous();
                self.state.set_status(DEFAULT_STATUS);
            }
            KeyCode::Char('h') if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.state.focus = self.state.focus.previous();
                self.state.set_status(DEFAULT_STATUS);
            }
            KeyCode::Up | KeyCode::Char('k') => self.move_up(),
            KeyCode::Down | KeyCode::Char('j') => self.move_down(),
            KeyCode::PageUp => self.scroll_details(-5),
            KeyCode::PageDown => self.scroll_details(5),
            KeyCode::Esc => {
                self.state.search_query.clear();
                self.refresh_commands();
                self.state.set_status(DEFAULT_STATUS);
            }
            _ => {}
        }

        Ok(())
    }

    pub fn handle_paste(&mut self, text: &str) {
        if self.state.search_mode {
            self.state
                .search_query
                .push_str(&normalize_pasted_text(text));
            self.refresh_commands();
            return;
        }

        if let Some(form) = self.state.command_form.as_mut() {
            form.insert_str(text);
            form.clear_errors();
            return;
        }

        if let Some(form) = self.state.placeholder_form.as_mut() {
            form.insert_str(text);
        }
    }

    fn handle_search_input(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.state.search_mode = false;
                self.state.set_status(DEFAULT_STATUS);
            }
            KeyCode::Enter => {
                self.state.search_mode = false;
                self.state.focus = FocusPane::Commands;
                self.state.set_status(format!(
                    "検索結果: {} 件",
                    self.state.visible_command_indices.len()
                ));
            }
            _ if is_backspace_key(key) => {
                self.state.search_query.pop();
                self.refresh_commands();
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.state.search_query.clear();
                self.refresh_commands();
            }
            KeyCode::Char(ch) if is_text_input_key(key) => {
                self.state.search_query.push(ch);
                self.refresh_commands();
            }
            _ => {}
        }
    }

    fn handle_command_form_key(&mut self, key: KeyEvent) -> Result<()> {
        let current_field = self
            .state
            .command_form
            .as_ref()
            .map(|form| form.current_field);

        match key.code {
            KeyCode::Esc => {
                self.state.command_form = None;
                self.state.set_status("フォーム入力をキャンセルしました");
            }
            KeyCode::Tab | KeyCode::Down => {
                if let Some(form) = self.state.command_form.as_mut() {
                    form.next_field();
                    form.clear_errors();
                }
            }
            KeyCode::BackTab | KeyCode::Up => {
                if let Some(form) = self.state.command_form.as_mut() {
                    form.previous_field();
                    form.clear_errors();
                }
            }
            KeyCode::Enter => self.submit_command_form()?,
            _ if is_backspace_key(key) => {
                if let Some(form) = self.state.command_form.as_mut() {
                    form.backspace();
                    form.clear_errors();
                }
            }
            KeyCode::Left | KeyCode::Right if current_field == Some(CommandFormField::Favorite) => {
                if let Some(form) = self.state.command_form.as_mut() {
                    form.toggle_favorite();
                    form.clear_errors();
                }
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Some(form) = self.state.command_form.as_mut() {
                    form.clear_current_field();
                    form.clear_errors();
                }
            }
            KeyCode::Char(' ') if current_field == Some(CommandFormField::Favorite) => {
                if let Some(form) = self.state.command_form.as_mut() {
                    form.toggle_favorite();
                    form.clear_errors();
                }
            }
            KeyCode::Char(ch) if is_text_input_key(key) => {
                if let Some(form) = self.state.command_form.as_mut() {
                    if current_field == Some(CommandFormField::Favorite) {
                        match ch {
                            '1' | 't' | 'T' | 'y' | 'Y' | 'x' | 'X' => form.set_favorite(true),
                            '0' | 'f' | 'F' | 'n' | 'N' => form.set_favorite(false),
                            _ => {}
                        }
                    } else {
                        form.insert_char(ch);
                    }
                    form.clear_errors();
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn handle_placeholder_form_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.state.placeholder_form = None;
                self.state
                    .set_status("プレースホルダ入力をキャンセルしました");
            }
            KeyCode::Tab | KeyCode::Down => {
                if let Some(form) = self.state.placeholder_form.as_mut() {
                    form.next_field();
                }
            }
            KeyCode::BackTab | KeyCode::Up => {
                if let Some(form) = self.state.placeholder_form.as_mut() {
                    form.previous_field();
                }
            }
            KeyCode::Enter => self.submit_placeholder_form(),
            _ if is_backspace_key(key) => {
                if let Some(form) = self.state.placeholder_form.as_mut() {
                    form.backspace();
                }
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Some(form) = self.state.placeholder_form.as_mut() {
                    form.clear_current_field();
                }
            }
            KeyCode::Char(ch) if is_text_input_key(key) => {
                if let Some(form) = self.state.placeholder_form.as_mut() {
                    form.insert_char(ch);
                }
            }
            _ => {}
        }
    }

    fn handle_delete_confirm_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('n') => {
                self.state.delete_confirm = None;
                self.state.set_status("削除をキャンセルしました");
            }
            KeyCode::Enter | KeyCode::Char('y') => self.submit_delete()?,
            _ => {}
        }

        Ok(())
    }

    fn copy_selected_command(&mut self) -> Result<()> {
        let Some(command) = self
            .state
            .selected_command()
            .map(|item| (item.command.clone(), item.title.clone()))
        else {
            self.state.set_status("コピー対象のコマンドがありません");
            return Ok(());
        };

        match clipboard::copy_to_clipboard(&command.0) {
            Ok(()) => {
                self.state
                    .set_status(format!("クリップボードへコピーしました: {}", command.1));
            }
            Err(error) => {
                self.state
                    .set_status(format!("クリップボードコピーに失敗しました: {error}"));
            }
        }

        Ok(())
    }

    fn open_add_form(&mut self) {
        let prefill_category = match self.state.selected_category() {
            Some(category) => match &category.filter {
                CategoryFilter::Named(name) => Some(name.as_str()),
                _ => None,
            },
            None => None,
        };

        self.state.command_form = Some(CommandFormState::new_add(prefill_category));
        self.state
            .set_status("追加フォーム: Tab/Shift-Tab で移動、Enter で保存、Esc でキャンセル");
    }

    fn open_edit_form(&mut self) {
        let Some(command) = self.state.selected_command().cloned() else {
            self.state.set_status("編集対象のコマンドがありません");
            return;
        };

        self.state.command_form = Some(CommandFormState::new_edit(&command));
        self.state
            .set_status("編集フォーム: Tab/Shift-Tab で移動、Enter で保存、Esc でキャンセル");
    }

    fn open_delete_confirm(&mut self) {
        let Some(command) = self.state.selected_command() else {
            self.state.set_status("削除対象のコマンドがありません");
            return;
        };

        self.state.delete_confirm = Some(DeleteConfirmState {
            id: command.id.clone(),
            title: command.title.clone(),
        });
        self.state
            .set_status("削除確認: Enter または y で削除、Esc または n でキャンセル");
    }

    fn submit_command_form(&mut self) -> Result<()> {
        let Some(form) = self.state.command_form.clone() else {
            return Ok(());
        };

        let errors = validate::validate_command_form(
            &form.data,
            &self.state.data.commands,
            form.original_id.as_deref(),
        );

        if !errors.is_empty() {
            if let Some(active_form) = self.state.command_form.as_mut() {
                active_form.errors = errors;
            }
            self.state.set_status("入力内容を確認してください");
            return Ok(());
        }

        let mut item = form.to_command_item();
        let mut next_data = self.state.data.clone();
        if item.id.trim().is_empty() {
            item.id = generate_command_id(&item.title, &next_data.commands);
        }

        match form.mode {
            CommandFormMode::Add => next_data.commands.push(item.clone()),
            CommandFormMode::Edit => {
                let target_id = form.original_id.as_deref().unwrap_or(item.id.as_str());
                if let Some(index) = next_data
                    .commands
                    .iter()
                    .position(|command| command.id == target_id)
                {
                    next_data.commands[index] = item.clone();
                } else {
                    if let Some(active_form) = self.state.command_form.as_mut() {
                        active_form.errors =
                            vec!["編集対象のコマンドが見つかりませんでした".to_string()];
                    }
                    self.state
                        .set_status("編集対象のコマンドが見つかりませんでした");
                    return Ok(());
                }
            }
        }

        if let Err(error) = store::save_command_file(&self.state.config_path, &next_data) {
            if let Some(active_form) = self.state.command_form.as_mut() {
                active_form.errors = vec![format!("保存に失敗しました: {error:#}")];
            }
            self.state.set_status("保存に失敗しました");
            return Ok(());
        }

        self.state.data = next_data;
        self.state.command_form = None;
        self.state.search_mode = false;
        self.state.search_query.clear();
        self.state.selected_category_idx = 0;
        self.state.focus = FocusPane::Commands;
        self.rebuild_categories();
        self.refresh_commands_with_target(Some(item.id.clone()));
        self.state.set_status(match form.mode {
            CommandFormMode::Add => format!("追加しました: {}", item.title),
            CommandFormMode::Edit => format!("更新しました: {}", item.title),
        });

        Ok(())
    }

    fn submit_placeholder_form(&mut self) {
        if let Some(form) = self.state.placeholder_form.clone() {
            self.state.selected_output = Some(form.resolve_command());
        }
    }

    fn submit_delete(&mut self) -> Result<()> {
        let Some(confirm) = self.state.delete_confirm.clone() else {
            return Ok(());
        };

        let next_target_id = self.neighbor_command_id();
        let mut next_data = self.state.data.clone();
        next_data
            .commands
            .retain(|command| command.id != confirm.id);

        if let Err(error) = store::save_command_file(&self.state.config_path, &next_data) {
            self.state
                .set_status(format!("削除の保存に失敗しました: {error:#}"));
            return Ok(());
        }

        self.state.data = next_data;
        self.state.delete_confirm = None;
        self.state.search_mode = false;
        self.state.search_query.clear();
        self.state.selected_category_idx = 0;
        self.state.focus = FocusPane::Commands;
        self.rebuild_categories();
        self.refresh_commands_with_target(next_target_id.filter(|id| id != &confirm.id));
        self.state
            .set_status(format!("削除しました: {}", confirm.title));

        Ok(())
    }

    fn output_selected_command(&mut self) {
        let Some(command) = self.state.selected_command().cloned() else {
            self.state.set_status("出力対象のコマンドがありません");
            return;
        };

        let placeholders = command.placeholders();
        if placeholders.is_empty() {
            self.state.selected_output = Some(command.command);
            return;
        }

        self.state.placeholder_form = Some(PlaceholderFormState::new(
            command.title,
            command.command,
            placeholders,
        ));
        self.state
            .set_status("プレースホルダ入力: Tab/Shift-Tab で移動、Enter で確定、Esc でキャンセル");
    }

    fn move_up(&mut self) {
        match self.state.focus {
            FocusPane::Categories => {
                if self.state.selected_category_idx > 0 {
                    self.state.selected_category_idx -= 1;
                    self.refresh_commands();
                }
            }
            FocusPane::Commands => {
                if self.state.selected_command_idx > 0 {
                    self.state.selected_command_idx -= 1;
                    self.state.details_scroll = 0;
                }
            }
            FocusPane::Details => self.scroll_details(-1),
        }
    }

    fn move_down(&mut self) {
        match self.state.focus {
            FocusPane::Categories => {
                if self.state.selected_category_idx + 1 < self.state.categories.len() {
                    self.state.selected_category_idx += 1;
                    self.refresh_commands();
                }
            }
            FocusPane::Commands => {
                if self.state.selected_command_idx + 1 < self.state.visible_command_indices.len() {
                    self.state.selected_command_idx += 1;
                    self.state.details_scroll = 0;
                }
            }
            FocusPane::Details => self.scroll_details(1),
        }
    }

    fn scroll_details(&mut self, delta: i16) {
        let current = self.state.details_scroll as i16;
        self.state.details_scroll = current.saturating_add(delta).max(0) as u16;
    }

    fn rebuild_categories(&mut self) {
        self.state.categories = filter::build_categories(&self.state.data.commands);
        if self.state.selected_category_idx >= self.state.categories.len() {
            self.state.selected_category_idx = 0;
        }
    }

    fn refresh_commands(&mut self) {
        self.refresh_commands_with_target(None);
    }

    fn refresh_commands_with_target(&mut self, explicit_target_id: Option<String>) {
        let target_id = explicit_target_id
            .or_else(|| self.state.selected_command().map(|item| item.id.clone()));

        let category_filter = self
            .state
            .selected_category()
            .map(|category| category.filter.clone())
            .unwrap_or(CategoryFilter::All);

        self.state.visible_command_indices = filter::filter_command_indices(
            &self.state.data.commands,
            &category_filter,
            &self.state.search_query,
        );

        self.state.selected_command_idx = match target_id {
            Some(target_id) => self
                .state
                .visible_command_indices
                .iter()
                .position(|index| self.state.data.commands[*index].id == target_id)
                .unwrap_or(0),
            None => 0,
        };

        if self.state.visible_command_indices.is_empty() {
            self.state.selected_command_idx = 0;
        } else if self.state.selected_command_idx >= self.state.visible_command_indices.len() {
            self.state.selected_command_idx = self.state.visible_command_indices.len() - 1;
        }

        self.state.details_scroll = 0;
    }

    fn neighbor_command_id(&self) -> Option<String> {
        let next_index = self.state.selected_command_idx + 1;

        self.state
            .visible_command_indices
            .get(next_index)
            .and_then(|index| self.state.data.commands.get(*index))
            .or_else(|| {
                self.state
                    .selected_command_idx
                    .checked_sub(1)
                    .and_then(|index| self.state.visible_command_indices.get(index))
                    .and_then(|index| self.state.data.commands.get(*index))
            })
            .map(|command| command.id.clone())
    }
}

fn is_backspace_key(key: KeyEvent) -> bool {
    matches!(key.code, KeyCode::Backspace)
        || matches!(key.code, KeyCode::Char('h')) && key.modifiers.contains(KeyModifiers::CONTROL)
}

fn is_text_input_key(key: KeyEvent) -> bool {
    let non_text_modifiers = KeyModifiers::CONTROL
        | KeyModifiers::ALT
        | KeyModifiers::SUPER
        | KeyModifiers::HYPER
        | KeyModifiers::META;

    !key.modifiers.intersects(non_text_modifiers)
}

fn normalize_pasted_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn generate_command_id(title: &str, commands: &[crate::model::CommandItem]) -> String {
    let mut base = String::new();
    let mut last_was_separator = false;

    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            base.push(ch.to_ascii_lowercase());
            last_was_separator = false;
        } else if !base.is_empty() && !last_was_separator {
            base.push('_');
            last_was_separator = true;
        }
    }

    while base.ends_with('_') {
        base.pop();
    }

    if base.is_empty() {
        base = "command".to_string();
    }

    let mut candidate = base.clone();
    let mut suffix = 2;
    while commands.iter().any(|command| command.id == candidate) {
        candidate = format!("{base}_{suffix}");
        suffix += 1;
    }

    candidate
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use super::{App, generate_command_id};
    use crate::form::{CommandFormField, PlaceholderFormState};
    use crate::model::{CommandFile, CommandItem};

    fn sample_command(id: &str) -> CommandItem {
        CommandItem {
            id: id.to_string(),
            category: "network".to_string(),
            title: "title".to_string(),
            command: "command".to_string(),
            description: String::new(),
            memo: String::new(),
            tags: Vec::new(),
            favorite: false,
        }
    }

    fn sample_app() -> App {
        App::new(
            CommandFile {
                version: 1,
                commands: vec![
                    CommandItem {
                        id: "nmap".to_string(),
                        category: "network".to_string(),
                        title: "Nmap".to_string(),
                        command: "nmap {target}".to_string(),
                        description: String::new(),
                        memo: String::new(),
                        tags: Vec::new(),
                        favorite: false,
                    },
                    CommandItem {
                        id: "curl".to_string(),
                        category: "web".to_string(),
                        title: "Curl".to_string(),
                        command: "curl {url}".to_string(),
                        description: String::new(),
                        memo: String::new(),
                        tags: Vec::new(),
                        favorite: false,
                    },
                ],
            },
            PathBuf::from("/tmp/cmdnote-test.toml"),
        )
    }

    #[test]
    fn generate_command_id_slugifies_title() {
        let generated = generate_command_id("Nmap SYN scan", &[]);
        assert_eq!(generated, "nmap_syn_scan");
    }

    #[test]
    fn generate_command_id_avoids_duplicates() {
        let generated = generate_command_id(
            "Nmap SYN scan",
            &[
                sample_command("nmap_syn_scan"),
                sample_command("nmap_syn_scan_2"),
            ],
        );
        assert_eq!(generated, "nmap_syn_scan_3");
    }

    #[test]
    fn generate_command_id_falls_back_when_title_has_no_ascii_word() {
        let generated = generate_command_id("!!!", &[]);
        assert_eq!(generated, "command");
    }

    #[test]
    fn command_form_treats_ctrl_h_as_backspace() {
        let mut app = sample_app();
        app.open_add_form();

        app.handle_key_event(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::NONE))
            .expect("plain h should be handled");
        assert_eq!(app.state.command_form.as_ref().unwrap().data.category, "h");

        app.handle_key_event(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL))
            .expect("ctrl-h should be handled");
        assert_eq!(app.state.command_form.as_ref().unwrap().data.category, "");
    }

    #[test]
    fn search_paste_appends_query_and_refreshes_results() {
        let mut app = sample_app();
        app.state.search_mode = true;

        app.handle_paste("nmap");

        assert_eq!(app.state.search_query, "nmap");
        assert_eq!(app.state.visible_command_indices.len(), 1);
        assert_eq!(app.state.selected_command().unwrap().id, "nmap");
    }

    #[test]
    fn command_form_paste_inserts_into_current_field() {
        let mut app = sample_app();
        app.open_add_form();

        app.handle_paste("network\r\nscan");

        assert_eq!(
            app.state.command_form.as_ref().unwrap().data.category,
            "network\nscan"
        );
    }

    #[test]
    fn command_form_paste_does_not_mutate_favorite_field() {
        let mut app = sample_app();
        app.open_add_form();
        let form = app.state.command_form.as_mut().unwrap();
        form.current_field = CommandFormField::Favorite;
        form.data.favorite = false;

        app.handle_paste("true");

        assert!(!app.state.command_form.as_ref().unwrap().data.favorite);
    }

    #[test]
    fn placeholder_form_paste_inserts_into_current_field() {
        let mut app = sample_app();
        app.state.placeholder_form = Some(PlaceholderFormState::new(
            "Nmap",
            "nmap {target}",
            vec!["target".to_string()],
        ));

        app.handle_paste("127.0.0.1\rscan");

        assert_eq!(
            app.state.placeholder_form.as_ref().unwrap().fields[0].value,
            "127.0.0.1\nscan"
        );
    }
}
