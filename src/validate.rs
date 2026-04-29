use crate::form::CommandFormData;
use crate::model::CommandItem;

pub fn validate_command_form(
    data: &CommandFormData,
    commands: &[CommandItem],
    original_id: Option<&str>,
) -> Vec<String> {
    let mut errors = Vec::new();

    if data.category.trim().is_empty() {
        errors.push("category は必須です".to_string());
    }
    if data.title.trim().is_empty() {
        errors.push("title は必須です".to_string());
    }
    if data.command.trim().is_empty() {
        errors.push("command は必須です".to_string());
    }

    let candidate_id = data.id.trim();
    if !candidate_id.is_empty() {
        let duplicated = commands.iter().any(|command| {
            command.id == candidate_id && original_id.is_none_or(|current| current != candidate_id)
        });

        if duplicated {
            errors.push(format!("id が重複しています: {candidate_id}"));
        }
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::validate_command_form;
    use crate::form::CommandFormData;
    use crate::model::CommandItem;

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

    #[test]
    fn validate_required_fields() {
        let errors = validate_command_form(&CommandFormData::default(), &[], None);
        assert_eq!(errors.len(), 3);
    }

    #[test]
    fn validate_duplicate_id() {
        let data = CommandFormData {
            id: "dup".to_string(),
            category: "network".to_string(),
            title: "title".to_string(),
            command: "command".to_string(),
            description: String::new(),
            memo: String::new(),
            tags_input: String::new(),
            favorite: false,
        };

        let errors = validate_command_form(&data, &[sample_command("dup")], None);
        assert!(errors.iter().any(|error| error.contains("重複")));
    }

    #[test]
    fn validate_allows_same_id_when_editing() {
        let data = CommandFormData {
            id: "same".to_string(),
            category: "network".to_string(),
            title: "title".to_string(),
            command: "command".to_string(),
            description: String::new(),
            memo: String::new(),
            tags_input: String::new(),
            favorite: false,
        };

        let errors = validate_command_form(&data, &[sample_command("same")], Some("same"));
        assert!(errors.is_empty());
    }
}
