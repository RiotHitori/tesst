use regex::Regex;

/// Extract Roblox username from TikTok comment
/// Supports formats like: rav_albert, duahaupower, user_name_123
pub fn extract_roblox_username(text: &str) -> Option<String> {
    // Pattern: continuous word with optional underscores (3-20 characters)
    // Matches: username, user_name, abc_def_123
    let re = Regex::new(r"\b([a-zA-Z0-9_]{3,20})\b").unwrap();

    // Find all potential usernames
    let candidates: Vec<String> = re
        .captures_iter(text)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string()))
        .collect();

    // Filter out common words and short strings
    for candidate in candidates {
        // Skip if too short or all numbers
        if candidate.len() < 3 || candidate.chars().all(|c| c.is_numeric()) {
            continue;
        }

        // Skip common words
        if is_common_word(&candidate.to_lowercase()) {
            continue;
        }

        // Valid Roblox username candidate
        return Some(candidate);
    }

    None
}

fn is_common_word(word: &str) -> bool {
    matches!(
        word,
        "the" | "and" | "for" | "you" | "are" | "not" | "but" | "can" | "all" | "one" | "two"
            | "three" | "this" | "that" | "with" | "have" | "from" | "they" | "what" | "when"
            | "user" | "name" | "admin" | "test"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_username_with_underscore() {
        assert_eq!(
            extract_roblox_username("my username is rav_albert"),
            Some("rav_albert".to_string())
        );
    }

    #[test]
    fn test_extract_username_no_underscore() {
        assert_eq!(
            extract_roblox_username("check duahaupower profile"),
            Some("duahaupower".to_string())
        );
    }

    #[test]
    fn test_extract_username_with_numbers() {
        assert_eq!(
            extract_roblox_username("add player123 please"),
            Some("player123".to_string())
        );
    }

    #[test]
    fn test_no_valid_username() {
        assert_eq!(extract_roblox_username("hello world test"), None);
    }

    #[test]
    fn test_mixed_format() {
        assert_eq!(
            extract_roblox_username("my_user_name is cool"),
            Some("my_user_name".to_string())
        );
    }
}
