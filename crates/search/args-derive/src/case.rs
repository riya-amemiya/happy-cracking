#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Boundary,
    Lower,
    Upper,
}

fn lower(letters: &[char]) -> String {
    letters
        .iter()
        .flat_map(|letter| letter.to_lowercase())
        .collect()
}

fn words(name: &str) -> Vec<String> {
    let mut found = Vec::new();
    for part in name.split(|letter: char| !letter.is_alphanumeric()) {
        let letters: Vec<char> = part.chars().collect();
        let mut start = 0;
        let mut mode = Mode::Boundary;
        for (i, &letter) in letters.iter().enumerate() {
            let Some(&next) = letters.get(i + 1) else {
                found.push(lower(&letters[start..]));
                break;
            };
            let next_mode = if letter.is_lowercase() {
                Mode::Lower
            } else if letter.is_uppercase() {
                Mode::Upper
            } else {
                mode
            };
            if next_mode == Mode::Lower && next.is_uppercase() {
                found.push(lower(&letters[start..=i]));
                start = i + 1;
                mode = Mode::Boundary;
            } else if mode == Mode::Upper && letter.is_uppercase() && next.is_lowercase() {
                found.push(lower(&letters[start..i]));
                start = i;
                mode = Mode::Boundary;
            } else {
                mode = next_mode;
            }
        }
    }
    found
}

pub fn kebab(name: &str) -> String {
    words(name).join("-")
}

pub fn shouty(name: &str) -> String {
    words(name).join("_").to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::{kebab, shouty};

    #[test]
    fn kebab_splits_before_a_capital_that_follows_a_small_letter() {
        assert_eq!(kebab("ForgeNone"), "forge-none");
        assert_eq!(kebab("HashExt"), "hash-ext");
    }

    #[test]
    fn kebab_keeps_digits_in_the_word_they_follow() {
        assert_eq!(kebab("Crc32Forge"), "crc32-forge");
        assert_eq!(kebab("A1z26"), "a1z26");
        assert_eq!(kebab("Utf16le"), "utf16le");
    }

    #[test]
    fn kebab_ends_a_run_of_capitals_before_its_last_capital() {
        assert_eq!(kebab("HTTPLoad"), "http-load");
    }

    #[test]
    fn kebab_joins_the_parts_of_a_field_name() {
        assert_eq!(kebab("min_len"), "min-len");
        assert_eq!(kebab("input"), "input");
    }

    #[test]
    fn kebab_skips_the_empty_parts_between_underscores() {
        assert_eq!(kebab("_min__len_"), "min-len");
    }

    #[test]
    fn shouty_joins_capital_words_with_underscores() {
        assert_eq!(shouty("min_len"), "MIN_LEN");
        assert_eq!(shouty("input"), "INPUT");
    }
}
