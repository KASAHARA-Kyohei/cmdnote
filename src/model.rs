use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::form::{CommandFormState, DeleteConfirmState, PlaceholderFormState};

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandFile {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub commands: Vec<CommandItem>,
}

impl Default for CommandFile {
    fn default() -> Self {
        Self {
            version: default_version(),
            commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CommandItem {
    pub id: String,
    pub category: String,
    pub title: String,
    pub command: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub memo: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub favorite: bool,
}

impl CommandItem {
    pub fn placeholders(&self) -> Vec<String> {
        let mut placeholders = Vec::new();
        let mut buffer = String::new();
        let mut inside = false;

        for ch in self.command.chars() {
            match ch {
                '{' if !inside => {
                    inside = true;
                    buffer.clear();
                }
                '}' if inside => {
                    let value = buffer.trim();
                    if !value.is_empty() && !placeholders.iter().any(|item| item == value) {
                        placeholders.push(value.to_string());
                    }
                    inside = false;
                }
                _ if inside => buffer.push(ch),
                _ => {}
            }
        }

        placeholders
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CategoryFilter {
    All,
    Favorites,
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryEntry {
    pub label: String,
    pub filter: CategoryFilter,
}

impl CategoryEntry {
    pub fn all() -> Self {
        Self {
            label: "All".to_string(),
            filter: CategoryFilter::All,
        }
    }

    pub fn favorites() -> Self {
        Self {
            label: "Favorites".to_string(),
            filter: CategoryFilter::Favorites,
        }
    }

    pub fn named(name: impl Into<String>) -> Self {
        let label = name.into();
        Self {
            filter: CategoryFilter::Named(label.clone()),
            label,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Categories,
    Commands,
    Details,
}

impl FocusPane {
    pub fn next(self) -> Self {
        match self {
            Self::Categories => Self::Commands,
            Self::Commands => Self::Details,
            Self::Details => Self::Categories,
        }
    }

    pub fn previous(self) -> Self {
        match self {
            Self::Categories => Self::Details,
            Self::Commands => Self::Categories,
            Self::Details => Self::Commands,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub config_path: PathBuf,
    pub data: CommandFile,
    pub categories: Vec<CategoryEntry>,
    pub selected_category_idx: usize,
    pub visible_command_indices: Vec<usize>,
    pub selected_command_idx: usize,
    pub focus: FocusPane,
    pub search_query: String,
    pub search_mode: bool,
    pub command_form: Option<CommandFormState>,
    pub placeholder_form: Option<PlaceholderFormState>,
    pub delete_confirm: Option<DeleteConfirmState>,
    pub details_scroll: u16,
    pub status_message: String,
    pub should_quit: bool,
    pub selected_output: Option<String>,
}

impl AppState {
    pub fn selected_category(&self) -> Option<&CategoryEntry> {
        self.categories.get(self.selected_category_idx)
    }

    pub fn selected_command(&self) -> Option<&CommandItem> {
        self.visible_command_indices
            .get(self.selected_command_idx)
            .and_then(|index| self.data.commands.get(*index))
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status_message = message.into();
    }
}
