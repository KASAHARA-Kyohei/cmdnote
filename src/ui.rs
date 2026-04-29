use std::path::Path;

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::prelude::{Alignment, Color, Line, Modifier, Span, Style};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::{Frame, text::Text, widgets::List, widgets::ListItem};
use unicode_width::UnicodeWidthChar;

use crate::app::App;
use crate::form::{CommandFormField, CommandFormState, DeleteConfirmState, PlaceholderFormState};
use crate::model::{CommandItem, FocusPane};

pub fn draw(frame: &mut Frame, app: &App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(frame.area());

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(20),
            Constraint::Percentage(30),
            Constraint::Percentage(50),
        ])
        .split(root[0]);

    let footer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(2)])
        .split(root[1]);

    draw_categories(frame, app, body[0]);
    draw_commands(frame, app, body[1]);
    draw_details(frame, app, body[2]);
    draw_search(frame, app, footer[0]);
    draw_status(frame, app, footer[1]);

    let state = app.state();
    if let Some(form) = &state.command_form {
        draw_command_form_modal(frame, form);
    } else if let Some(form) = &state.placeholder_form {
        draw_placeholder_modal(frame, form);
    } else if let Some(confirm) = &state.delete_confirm {
        draw_delete_confirm_modal(frame, confirm);
    }
}

fn draw_categories(frame: &mut Frame, app: &App, area: Rect) {
    let state = app.state();
    let items = state
        .categories
        .iter()
        .enumerate()
        .map(|(index, category)| {
            let style = list_item_style(
                index == state.selected_category_idx,
                state.focus == FocusPane::Categories,
            );
            ListItem::new(category.label.clone()).style(style)
        })
        .collect::<Vec<_>>();

    let list = List::new(items).block(pane_block(
        "Categories",
        state.focus == FocusPane::Categories,
    ));
    frame.render_widget(list, area);
}

fn draw_commands(frame: &mut Frame, app: &App, area: Rect) {
    let state = app.state();
    let title = if state.search_query.is_empty() {
        format!("Commands ({})", state.visible_command_indices.len())
    } else {
        format!(
            "Commands ({}) / Search: {}",
            state.visible_command_indices.len(),
            state.search_query
        )
    };

    let items = if state.visible_command_indices.is_empty() {
        vec![
            ListItem::new("一致するコマンドがありません")
                .style(Style::default().fg(Color::DarkGray)),
        ]
    } else {
        state
            .visible_command_indices
            .iter()
            .enumerate()
            .filter_map(|(visible_index, command_index)| {
                state.data.commands.get(*command_index).map(|command| {
                    let prefix = if command.favorite { "★ " } else { "" };
                    let style = list_item_style(
                        visible_index == state.selected_command_idx,
                        state.focus == FocusPane::Commands,
                    );
                    ListItem::new(format!("{prefix}{}", command.title)).style(style)
                })
            })
            .collect::<Vec<_>>()
    };

    let list = List::new(items).block(pane_block(&title, state.focus == FocusPane::Commands));
    frame.render_widget(list, area);
}

fn draw_details(frame: &mut Frame, app: &App, area: Rect) {
    let state = app.state();
    let block = pane_block("Details", state.focus == FocusPane::Details);
    let content_width = area.width.saturating_sub(2).max(1) as usize;

    let paragraph = if let Some(command) = state.selected_command() {
        Paragraph::new(command_details(command, content_width))
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((state.details_scroll, 0))
    } else {
        Paragraph::new("コマンドを選択してください")
            .block(block)
            .alignment(Alignment::Center)
    };

    frame.render_widget(paragraph, area);
}

fn draw_search(frame: &mut Frame, app: &App, area: Rect) {
    let state = app.state();
    let search_prompt = if state.search_mode {
        "Search*"
    } else {
        "Search"
    };
    let search_value = if state.search_mode {
        format!("{}_", state.search_query)
    } else if state.search_query.is_empty() {
        "-".to_string()
    } else {
        state.search_query.clone()
    };

    let style = if state.search_mode {
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Gray)
    };

    let paragraph = Paragraph::new(Line::from(vec![
        Span::styled(format!("{search_prompt}: "), style),
        Span::raw(search_value),
    ]));

    frame.render_widget(paragraph, area);
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let state = app.state();
    let help = footer_help_text(
        state.config_path.as_path(),
        std::env::var_os("CMDNOTE_CONFIG").is_some(),
    );
    let paragraph = Paragraph::new(Text::from(vec![
        Line::from(vec![
            Span::styled("Status: ", Style::default().fg(Color::Cyan)),
            Span::raw(state.status_message.clone()),
        ]),
        Line::from(Span::styled(help, Style::default().fg(Color::DarkGray))),
    ]));

    frame.render_widget(paragraph, area);
}

fn draw_command_form_modal(frame: &mut Frame, form: &CommandFormState) {
    let area = centered_rect(76, 78, frame.area());
    let block = Block::default()
        .title(form.title())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    frame.render_widget(Clear, area);
    frame.render_widget(block, area);

    let inner = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Min(8),
            Constraint::Length(5),
            Constraint::Length(2),
        ])
        .split(area);
    let content_width = inner[0].width.saturating_sub(1).max(1) as usize;

    let mut lines = Vec::new();
    for field in CommandFormField::all() {
        let is_active = *field == form.current_field;
        let value = form.field_value(*field);
        let decorated_value = if is_active && *field != CommandFormField::Favorite {
            format!("{value}_")
        } else {
            value
        };
        let line = format!("{:<12} {}", field.label(), decorated_value);
        let style = if is_active {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };

        lines.push(Line::from(Span::styled(
            truncate_text(&line, content_width),
            style,
        )));
    }

    let fields = Paragraph::new(Text::from(lines))
        .block(Block::default().title("Fields").borders(Borders::ALL))
        .wrap(Wrap { trim: false });
    frame.render_widget(fields, inner[0]);

    let error_text = if form.errors.is_empty() {
        Text::from(vec![
            Line::from(Span::styled(
                "必須: category / title / command",
                Style::default().fg(Color::DarkGray),
            )),
            Line::from(Span::styled(
                "id は自動生成。tags はカンマ区切り、favorite は Space で切替",
                Style::default().fg(Color::DarkGray),
            )),
        ])
    } else {
        Text::from(
            form.errors
                .iter()
                .map(|error| {
                    Line::from(Span::styled(error.clone(), Style::default().fg(Color::Red)))
                })
                .collect::<Vec<_>>(),
        )
    };
    let errors = Paragraph::new(error_text)
        .block(Block::default().title("Validation").borders(Borders::ALL))
        .wrap(Wrap { trim: false });
    frame.render_widget(errors, inner[1]);

    let help = Paragraph::new("Tab/Shift-Tab: 移動  Enter: 保存  Esc: キャンセル")
        .alignment(Alignment::Center);
    frame.render_widget(help, inner[2]);
}

fn draw_placeholder_modal(frame: &mut Frame, form: &PlaceholderFormState) {
    let area = centered_rect(70, 60, frame.area());
    let block = Block::default()
        .title(format!("Placeholders: {}", form.title))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Yellow));

    frame.render_widget(Clear, area);
    frame.render_widget(block, area);

    let inner = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([Constraint::Min(4), Constraint::Length(2)])
        .split(area);
    let content_width = inner[0].width.saturating_sub(1).max(1) as usize;

    let mut lines = Vec::new();
    for (index, field) in form.fields.iter().enumerate() {
        let is_active = index == form.current_index;
        let value = if is_active {
            format!("{}_", field.value)
        } else {
            field.value.clone()
        };
        let line = format!("{:<12} {}", field.name, value);
        let style = if is_active {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        lines.push(Line::from(Span::styled(
            truncate_text(&line, content_width),
            style,
        )));
    }

    let fields = Paragraph::new(Text::from(lines))
        .block(Block::default().title("Input").borders(Borders::ALL))
        .wrap(Wrap { trim: false });
    frame.render_widget(fields, inner[0]);

    let help = Paragraph::new("Tab/Shift-Tab: 移動  Enter: 確定  Esc: キャンセル")
        .alignment(Alignment::Center);
    frame.render_widget(help, inner[1]);
}

fn draw_delete_confirm_modal(frame: &mut Frame, confirm: &DeleteConfirmState) {
    let area = centered_rect(52, 28, frame.area());
    let block = Block::default()
        .title("Delete Command")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Red));

    frame.render_widget(Clear, area);
    frame.render_widget(block, area);

    let inner = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([Constraint::Min(3), Constraint::Length(2)])
        .split(area);

    let body = Paragraph::new(Text::from(vec![
        Line::from("次のコマンドを削除しますか?"),
        Line::from(""),
        Line::from(Span::styled(
            confirm.title.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            confirm.id.clone(),
            Style::default().fg(Color::DarkGray),
        )),
    ]))
    .alignment(Alignment::Center)
    .wrap(Wrap { trim: false });
    frame.render_widget(body, inner[0]);

    let help = Paragraph::new("Enter/y: 削除  Esc/n: キャンセル").alignment(Alignment::Center);
    frame.render_widget(help, inner[1]);
}

fn compact_path(path: &Path) -> String {
    if let Ok(home) = std::env::var("HOME") {
        let home_path = Path::new(&home);
        if let Ok(relative) = path.strip_prefix(home_path) {
            return format!("~/{}", relative.display());
        }
    }

    path.display().to_string()
}

fn footer_help_text(config_path: &Path, has_override: bool) -> String {
    let help = "a:add  e:edit  d:delete  /:search  Enter:stdout  y:copy  q:quit";
    if has_override {
        format!("Config(override): {}  |  {help}", compact_path(config_path))
    } else {
        help.to_string()
    }
}

fn pane_block(title: &str, focused: bool) -> Block<'_> {
    let border_style = if focused {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(border_style)
}

fn list_item_style(selected: bool, focused: bool) -> Style {
    if selected && focused {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else if selected {
        Style::default()
            .fg(Color::White)
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    }
}

fn command_details(command: &CommandItem, width: usize) -> Text<'static> {
    let mut lines = Vec::new();
    let tags = if command.tags.is_empty() {
        "-".to_string()
    } else {
        command.tags.join(", ")
    };

    push_section(&mut lines, "title", &command.title, width);
    push_section(&mut lines, "command", &command.command, width);
    push_section(&mut lines, "description", &command.description, width);
    push_section(&mut lines, "memo", &command.memo, width);
    push_section(&mut lines, "tags", &tags, width);
    push_section(
        &mut lines,
        "favorite",
        if command.favorite { "true" } else { "false" },
        width,
    );

    let placeholders = command.placeholders();
    if !placeholders.is_empty() {
        let placeholder_text = placeholders.join(", ");
        push_section(&mut lines, "placeholders", &placeholder_text, width);
    }

    Text::from(lines)
}

fn push_section(lines: &mut Vec<Line<'static>>, label: &str, value: &str, width: usize) {
    lines.push(Line::from(Span::styled(
        label.to_string(),
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )));

    if value.trim().is_empty() {
        lines.push(Line::from("-"));
    } else {
        for line in value.lines() {
            for wrapped in wrap_text(line, width) {
                lines.push(Line::from(wrapped));
            }
        }
    }

    lines.push(Line::from(""));
}

fn wrap_text(value: &str, width: usize) -> Vec<String> {
    if value.is_empty() {
        return vec![String::new()];
    }

    let available_width = width.max(1);
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_width = 0;

    for ch in value.chars() {
        let ch_width = UnicodeWidthChar::width(ch).unwrap_or(0).max(1);
        if current_width + ch_width > available_width && !current.is_empty() {
            lines.push(current);
            current = String::new();
            current_width = 0;
        }

        current.push(ch);
        current_width += ch_width;
    }

    if !current.is_empty() {
        lines.push(current);
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

fn truncate_text(value: &str, width: usize) -> String {
    let available_width = width.max(1);
    let mut result = String::new();
    let mut current_width = 0;

    for ch in value.chars() {
        let ch_width = UnicodeWidthChar::width(ch).unwrap_or(0).max(1);
        if current_width + ch_width > available_width {
            if available_width > 1 {
                let mut truncated = String::new();
                let mut truncated_width = 0;
                for current in value.chars() {
                    let current_char_width = UnicodeWidthChar::width(current).unwrap_or(0).max(1);
                    if truncated_width + current_char_width >= available_width {
                        break;
                    }
                    truncated.push(current);
                    truncated_width += current_char_width;
                }
                truncated.push('…');
                return truncated;
            }
            return "…".to_string();
        }

        result.push(ch);
        current_width += ch_width;
    }

    result
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{footer_help_text, wrap_text};

    #[test]
    fn wrap_text_breaks_long_unspaced_text() {
        let lines = wrap_text("abcdefghijklmnopqrstuvwxyz", 8);
        assert_eq!(lines, vec!["abcdefgh", "ijklmnop", "qrstuvwx", "yz"]);
    }

    #[test]
    fn footer_help_text_hides_default_config_path() {
        let help = footer_help_text(Path::new("/tmp/commands.toml"), false);
        assert!(!help.contains("Config"));
        assert!(help.contains("a:add"));
    }

    #[test]
    fn footer_help_text_shows_override_config_path() {
        let help = footer_help_text(Path::new("/tmp/commands.toml"), true);
        assert!(help.contains("Config(override): /tmp/commands.toml"));
    }
}
