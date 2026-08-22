use crate::mecab::mecab_tokenize;
use crate::SRC_JSON;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json;

#[cfg(test)]
mod tests;

/// Which language a keyword belongs to, and which matching strategy
/// [`extract_keywords`] should use.
#[derive(PartialEq, Debug, Serialize, Deserialize, Clone)]
pub enum Language {
    English,
    Japanese,
}

/// The subject area a keyword belongs to. Metadata only -- matching ignores it.
#[derive(PartialEq, Debug, Serialize, Deserialize, Clone)]
pub enum Category {
    MachineLearning,
    NaturalLanguageProcessing,
    Security,
    Organization,
    ComputerVision,
    Item,
    Topic,
    Task,
    Other,
}

/// One entry of the keyword database.
#[derive(PartialEq, Debug, Serialize, Deserialize, Clone)]
pub struct Keyword {
    pub word: String,
    pub alias: String,
    pub score: isize,
    pub language: Language,
    pub category: Category,
}

impl Keyword {
    /// The regular expression this keyword is matched with.
    pub fn get_keyword_ptn(&self) -> String {
        // _keyword = self.word.lower().replace("-", r"(\-|\s)*").replace(" ", r"(\s|\-)*")
        // return re.compile(
        //     rf"""(?P<PREK>(^|\s|\(|'|")+)(?P<KEYWORD>{_keyword}(s|ing|al|d|ed|\-[^\s]+)*)(?P<POSTK>($|\s|\.|,|:|;|\)|'|")+)""",
        //     flags=re.IGNORECASE | re.MULTILINE | re.DOTALL,
        // Split on the separators first, escape each literal segment, then rejoin with the
        // separator pattern. Escaping before splitting would corrupt the pattern, and not
        // escaping at all lets metacharacters through -- e.g. the `.` in "GPT-5.4" would
        // act as a wildcard and match "GPT-5x4".
        let kwd = self
            .word
            .to_lowercase()
            .split(|c| c == '-' || c == ' ')
            .map(regex::escape)
            .collect::<Vec<String>>()
            .join(r"(\s|\-)*");
        let ptn = format!(
            r#"(^|\s|\(|'|"|\-)+(?i){}(s|ing|al|d|ed|\-[^\s]+)*($|\s|\)|\(|\.|,|:|;|\)|'|")+"#,
            kwd
        );
        return ptn;
    }
}

/// Load the keyword database embedded in the crate.
///
/// # Panics
///
/// If the embedded JSON cannot be parsed.
pub fn load_keywords() -> Vec<Keyword> {
    return serde_json::from_slice(SRC_JSON).expect("Unable to parse json");
}

/// Load a keyword database from a JSON file in the same format as the bundled one.
///
/// # Panics
///
/// If the file cannot be read or its JSON cannot be parsed.
pub fn load_keywords_from_rsc(rsc: &str) -> Vec<Keyword> {
    let src_json = std::fs::read_to_string(rsc).expect("Unable to read file");
    return serde_json::from_str(&src_json).expect("Unable to parse json");
}

/// Return every keyword whose pattern matches `text`, in database order.
///
/// `lang` selects the matching strategy rather than filtering `keywords`: every entry is
/// tried in whichever mode is given. Overlapping entries each report a hit, so sum the
/// scores instead of assuming one hit per concept.
pub fn extract_keywords(text: &str, keywords: Vec<Keyword>, lang: Language) -> Vec<Keyword> {
    let mut extracted_keywords: Vec<Keyword> = Vec::new();

    if lang == Language::English {
        keywords.iter().for_each(|keyword| {
            let re_str = keyword.get_keyword_ptn();
            let re = Regex::new(&re_str).unwrap();
            if re.is_match(text) {
                extracted_keywords.push(keyword.clone());
            }
        });
    } else if lang == Language::Japanese {
        let tokens = mecab_tokenize(text);
        let mecabed_text = tokens
            .iter()
            .map(|t| t.surface.clone())
            .collect::<Vec<String>>()
            .join(" ");
        keywords.iter().for_each(|keyword| {
            let re_str = keyword.get_keyword_ptn();
            let re = Regex::new(&re_str).unwrap();
            if text.contains(&keyword.word) {
                extracted_keywords.push(keyword.clone());
            } else if re.is_match(&mecabed_text) {
                extracted_keywords.push(keyword.clone());
            }
        });
    }

    return extracted_keywords;
}
