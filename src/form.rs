use crate::model::CommandItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandFormMode {
    Add,
    Edit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandFormField {
    Category,
    Title,
    Command,
    Description,
    Memo,
    Tags,
    Favorite,
}

const COMMAND_FORM_FIELDS: [CommandFormField; 7] = [
    CommandFormField::Category,
    CommandFormField::Title,
    CommandFormField::Command,
    CommandFormField::Description,
    CommandFormField::Memo,
    CommandFormField::Tags,
    CommandFormField::Favorite,
];

impl CommandFormField {
    pub fn all() -> &'static [Self] {
        &COMMAND_FORM_FIELDS
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Category => "category",
            Self::Title => "title",
            Self::Command => "command",
            Self::Description => "description",
            Self::Memo => "memo",
            Self::Tags => "tags",
            Self::Favorite => "favorite",
        }
    }

    pub fn next(self) -> Self {
        let fields = Self::all();
        let index = fields.iter().position(|field| *field == self).unwrap_or(0);
        fields[(index + 1) % fields.len()]
    }

    pub fn previous(self) -> Self {
        let fields = Self::all();
        let index = fields.iter().position(|field| *field == self).unwrap_or(0);
        fields[(index + fields.len() - 1) % fields.len()]
    }
}

#[derive(Debug, Clone, Default)]
pub struct CommandFormData {
    pub id: String,
    pub category: String,
    pub title: String,
    pub command: String,
    pub description: String,
    pub memo: String,
    pub tags_input: String,
    pub favorite: bool,
}

impl CommandFormData {
    pub fn from_command(item: &CommandItem) -> Self {
        Self {
            id: item.id.clone(),
            category: item.category.clone(),
            title: item.title.clone(),
            command: item.command.clone(),
            description: item.description.clone(),
            memo: item.memo.clone(),
            tags_input: item.tags.join(", "),
            favorite: item.favorite,
        }
    }

    pub fn to_command_item(&self) -> CommandItem {
        CommandItem {
            id: self.id.trim().to_string(),
            category: self.category.trim().to_string(),
            title: self.title.trim().to_string(),
            command: self.command.trim().to_string(),
            description: self.description.trim().to_string(),
            memo: self.memo.trim().to_string(),
            tags: self
                .tags_input
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
                .collect(),
            favorite: self.favorite,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CommandFormState {
    pub mode: CommandFormMode,
    pub current_field: CommandFormField,
    pub data: CommandFormData,
    pub original_id: Option<String>,
    pub errors: Vec<String>,
}

impl CommandFormState {
    pub fn new_add(prefill_category: Option<&str>) -> Self {
        let mut data = CommandFormData::default();
        if let Some(category) = prefill_category {
            data.category = category.to_string();
        }

        Self {
            mode: CommandFormMode::Add,
            current_field: CommandFormField::Category,
            data,
            original_id: None,
            errors: Vec::new(),
        }
    }

    pub fn new_edit(item: &CommandItem) -> Self {
        Self {
            mode: CommandFormMode::Edit,
            current_field: CommandFormField::Category,
            data: CommandFormData::from_command(item),
            original_id: Some(item.id.clone()),
            errors: Vec::new(),
        }
    }

    pub fn title(&self) -> &'static str {
        match self.mode {
            CommandFormMode::Add => "Add Command",
            CommandFormMode::Edit => "Edit Command",
        }
    }

    pub fn next_field(&mut self) {
        self.current_field = self.current_field.next();
    }

    pub fn previous_field(&mut self) {
        self.current_field = self.current_field.previous();
    }

    pub fn clear_errors(&mut self) {
        self.errors.clear();
    }

    pub fn insert_char(&mut self, ch: char) {
        if let Some(value) = self.current_text_field_mut() {
            value.push(ch);
        }
    }

    pub fn insert_str(&mut self, text: &str) {
        if let Some(value) = self.current_text_field_mut() {
            value.push_str(&normalize_pasted_text(text));
        }
    }

    pub fn backspace(&mut self) {
        if let Some(value) = self.current_text_field_mut() {
            value.pop();
        }
    }

    pub fn clear_current_field(&mut self) {
        if let Some(value) = self.current_text_field_mut() {
            value.clear();
        }
    }

    pub fn set_favorite(&mut self, value: bool) {
        self.data.favorite = value;
    }

    pub fn toggle_favorite(&mut self) {
        self.data.favorite = !self.data.favorite;
    }

    pub fn field_value(&self, field: CommandFormField) -> String {
        match field {
            CommandFormField::Category => self.data.category.clone(),
            CommandFormField::Title => self.data.title.clone(),
            CommandFormField::Command => self.data.command.clone(),
            CommandFormField::Description => self.data.description.clone(),
            CommandFormField::Memo => self.data.memo.clone(),
            CommandFormField::Tags => self.data.tags_input.clone(),
            CommandFormField::Favorite => {
                if self.data.favorite {
                    "[x] true".to_string()
                } else {
                    "[ ] false".to_string()
                }
            }
        }
    }

    pub fn to_command_item(&self) -> CommandItem {
        self.data.to_command_item()
    }

    fn current_text_field_mut(&mut self) -> Option<&mut String> {
        match self.current_field {
            CommandFormField::Category => Some(&mut self.data.category),
            CommandFormField::Title => Some(&mut self.data.title),
            CommandFormField::Command => Some(&mut self.data.command),
            CommandFormField::Description => Some(&mut self.data.description),
            CommandFormField::Memo => Some(&mut self.data.memo),
            CommandFormField::Tags => Some(&mut self.data.tags_input),
            CommandFormField::Favorite => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlaceholderField {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct PlaceholderFormState {
    pub title: String,
    pub template: String,
    pub fields: Vec<PlaceholderField>,
    pub current_index: usize,
}

impl PlaceholderFormState {
    pub fn new(title: impl Into<String>, template: impl Into<String>, names: Vec<String>) -> Self {
        Self {
            title: title.into(),
            template: template.into(),
            fields: names
                .into_iter()
                .map(|name| PlaceholderField {
                    name,
                    value: String::new(),
                })
                .collect(),
            current_index: 0,
        }
    }

    pub fn next_field(&mut self) {
        if !self.fields.is_empty() {
            self.current_index = (self.current_index + 1) % self.fields.len();
        }
    }

    pub fn previous_field(&mut self) {
        if !self.fields.is_empty() {
            self.current_index = (self.current_index + self.fields.len() - 1) % self.fields.len();
        }
    }

    pub fn insert_char(&mut self, ch: char) {
        if let Some(field) = self.fields.get_mut(self.current_index) {
            field.value.push(ch);
        }
    }

    pub fn insert_str(&mut self, text: &str) {
        if let Some(field) = self.fields.get_mut(self.current_index) {
            field.value.push_str(&normalize_pasted_text(text));
        }
    }

    pub fn backspace(&mut self) {
        if let Some(field) = self.fields.get_mut(self.current_index) {
            field.value.pop();
        }
    }

    pub fn clear_current_field(&mut self) {
        if let Some(field) = self.fields.get_mut(self.current_index) {
            field.value.clear();
        }
    }

    pub fn resolve_command(&self) -> String {
        let mut rendered = self.template.clone();

        for field in &self.fields {
            let placeholder = format!("{{{}}}", field.name);
            rendered = rendered.replace(&placeholder, &field.value);
        }

        rendered
    }
}

fn normalize_pasted_text(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[derive(Debug, Clone)]
pub struct DeleteConfirmState {
    pub id: String,
    pub title: String,
}

#[cfg(test)]
mod tests {
    use super::{CommandFormData, PlaceholderFormState};

    #[test]
    fn to_command_item_parses_tags() {
        let data = CommandFormData {
            id: "id".to_string(),
            category: "network".to_string(),
            title: "title".to_string(),
            command: "cmd".to_string(),
            description: String::new(),
            memo: String::new(),
            tags_input: "a, b, , c".to_string(),
            favorite: true,
        };

        let item = data.to_command_item();
        assert_eq!(item.tags, vec!["a", "b", "c"]);
        assert!(item.favorite);
    }

    #[test]
    fn placeholder_form_replaces_values() {
        let mut form = PlaceholderFormState::new(
            "test",
            "nmap {target} --script {script}",
            vec!["target".to_string(), "script".to_string()],
        );
        form.fields[0].value = "127.0.0.1".to_string();
        form.fields[1].value = "default".to_string();

        assert_eq!(form.resolve_command(), "nmap 127.0.0.1 --script default");
    }
}
