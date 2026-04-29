use std::collections::BTreeSet;

use crate::model::{CategoryEntry, CategoryFilter, CommandItem};

pub fn build_categories(commands: &[CommandItem]) -> Vec<CategoryEntry> {
    let mut unique_categories = BTreeSet::new();

    for command in commands {
        let category = command.category.trim();
        if !category.is_empty() {
            unique_categories.insert(category.to_string());
        }
    }

    let mut categories = vec![CategoryEntry::all(), CategoryEntry::favorites()];
    categories.extend(unique_categories.into_iter().map(CategoryEntry::named));
    categories
}

pub fn filter_command_indices(
    commands: &[CommandItem],
    category_filter: &CategoryFilter,
    query: &str,
) -> Vec<usize> {
    commands
        .iter()
        .enumerate()
        .filter(|(_, item)| matches_category(item, category_filter) && matches_query(item, query))
        .map(|(index, _)| index)
        .collect()
}

fn matches_category(item: &CommandItem, category_filter: &CategoryFilter) -> bool {
    match category_filter {
        CategoryFilter::All => true,
        CategoryFilter::Favorites => item.favorite,
        CategoryFilter::Named(name) => item.category == *name,
    }
}

fn matches_query(item: &CommandItem, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }

    let fields = [
        item.category.as_str(),
        item.title.as_str(),
        item.command.as_str(),
        item.description.as_str(),
        item.memo.as_str(),
    ];

    fields
        .iter()
        .any(|field| field.to_lowercase().contains(&query))
        || item
            .tags
            .iter()
            .any(|tag| tag.to_lowercase().contains(&query))
}

#[cfg(test)]
mod tests {
    use super::filter_command_indices;
    use crate::model::{CategoryFilter, CommandItem};

    fn sample_command() -> CommandItem {
        CommandItem {
            id: "cmd_001".to_string(),
            category: "network".to_string(),
            title: "Nmap SYN scan".to_string(),
            command: "nmap -sS -T4 target".to_string(),
            description: "TCP SYN scan".to_string(),
            memo: "favorite note".to_string(),
            tags: vec!["nmap".to_string(), "scan".to_string()],
            favorite: true,
        }
    }

    #[test]
    fn search_matches_requested_fields() {
        let command = sample_command();
        let commands = vec![command];

        for query in ["network", "nmap", "SYN", "favorite note", "scan"] {
            let result = filter_command_indices(&commands, &CategoryFilter::All, query);
            assert_eq!(result, vec![0], "query should match: {query}");
        }
    }

    #[test]
    fn search_does_not_match_id() {
        let command = sample_command();
        let commands = vec![command];

        let result = filter_command_indices(&commands, &CategoryFilter::All, "cmd_001");
        assert!(result.is_empty());
    }
}
