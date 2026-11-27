use crate::mecab::mecab_tokenize_with_ranges;
use crate::SRC_JSON;
use regex::Regex;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

#[cfg(test)]
mod tests;

type RegexSlot = Arc<OnceLock<Arc<Regex>>>;

static REGEX_CACHE: LazyLock<Mutex<HashMap<String, RegexSlot>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn compiled_regex(pattern: &str) -> Arc<Regex> {
    let slot = {
        let mut cache = REGEX_CACHE.lock().unwrap();
        Arc::clone(cache.entry(pattern.to_owned()).or_default())
    };
    Arc::clone(slot.get_or_init(|| Arc::new(Regex::new(pattern).unwrap())))
}

/// Which language a keyword belongs to, and which matching strategy
/// [`extract_keywords`] should use.
#[derive(PartialEq, Debug, Serialize, Deserialize, Clone, Copy, Eq, Hash)]
pub enum Language {
    English,
    Japanese,
}

/// The subject area a keyword belongs to. Metadata only -- matching ignores it.
///
/// The nine named variants are the categories built into the bundled database. Other
/// strings deserialize as [`Category::Custom`]. Category names are case-sensitive and
/// surrounding whitespace is trimmed; an empty name is a deserialization error, while
/// [`From`] and [`FromStr`] map it to [`Category::Other`]. Equality and hashing compare
/// [`Category::as_str`], so `Custom("Security".into())` equals [`Category::Security`].
/// The default is [`Category::Other`].
///
/// # Examples
///
/// ```
/// use keywords::rsc::Category;
///
/// assert_eq!(Category::from("Security"), Category::Security);
/// assert_eq!(Category::from("security"), Category::Custom("security".into()));
/// assert_eq!(Category::Custom("Security".into()), Category::Security);
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, Default)]
pub enum Category {
    MachineLearning,
    NaturalLanguageProcessing,
    Security,
    Organization,
    ComputerVision,
    Item,
    Topic,
    Task,
    #[default]
    Other,
    /// A category not built into this crate.
    Custom(String),
}

impl Category {
    /// Return the serialized category name.
    pub fn as_str(&self) -> &str {
        match self {
            Self::MachineLearning => "MachineLearning",
            Self::NaturalLanguageProcessing => "NaturalLanguageProcessing",
            Self::Security => "Security",
            Self::Organization => "Organization",
            Self::ComputerVision => "ComputerVision",
            Self::Item => "Item",
            Self::Topic => "Topic",
            Self::Task => "Task",
            Self::Other => "Other",
            Self::Custom(value) => value,
        }
    }
}

impl PartialEq for Category {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Category {}

impl Hash for Category {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl fmt::Display for Category {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl From<&str> for Category {
    fn from(value: &str) -> Self {
        match value.trim() {
            "MachineLearning" => Self::MachineLearning,
            "NaturalLanguageProcessing" => Self::NaturalLanguageProcessing,
            "Security" => Self::Security,
            "Organization" => Self::Organization,
            "ComputerVision" => Self::ComputerVision,
            "Item" => Self::Item,
            "Topic" => Self::Topic,
            "Task" => Self::Task,
            "Other" | "" => Self::Other,
            value => Self::Custom(value.to_string()),
        }
    }
}

impl From<String> for Category {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

impl FromStr for Category {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(Self::from(value))
    }
}

impl Serialize for Category {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Category {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        if value.trim().is_empty() {
            return Err(serde::de::Error::custom("category must not be empty"));
        }
        Ok(Self::from(value))
    }
}

/// One entry of the keyword database.
///
/// When deserializing JSON, `alias` defaults to `word` and `category` defaults to
/// [`Category::Other`]. Serialization always includes every public field.
#[non_exhaustive]
#[derive(PartialEq, Debug, Serialize, Deserialize, Clone)]
#[serde(from = "KeywordDefinition")]
pub struct Keyword {
    pub word: String,
    pub alias: String,
    pub score: isize,
    pub language: Language,
    pub category: Category,
}

#[derive(Deserialize)]
struct KeywordDefinition {
    word: String,
    #[serde(default, deserialize_with = "deserialize_present_alias")]
    alias: Option<String>,
    score: isize,
    language: Language,
    #[serde(default)]
    category: Category,
}

fn deserialize_present_alias<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    String::deserialize(deserializer).map(Some)
}

impl From<KeywordDefinition> for Keyword {
    fn from(definition: KeywordDefinition) -> Self {
        let alias = definition.alias.unwrap_or_else(|| definition.word.clone());
        Self {
            word: definition.word,
            alias,
            score: definition.score,
            language: definition.language,
            category: definition.category,
        }
    }
}

/// A recoverable error from loading or merging keyword data.
///
/// # Examples
///
/// ```
/// use keywords::rsc::{load_keywords_from_reader, KeywordsError};
///
/// let error = load_keywords_from_reader("not json".as_bytes()).unwrap_err();
/// assert!(matches!(error, KeywordsError::Json { .. }));
/// ```
#[derive(Debug)]
pub enum KeywordsError {
    /// Reading the input failed.
    Io {
        /// The input path, when the operation used a path.
        path: Option<PathBuf>,
        /// The underlying IO error.
        source: std::io::Error,
    },
    /// Deserializing the JSON failed.
    Json {
        /// The input path, when the operation used a path.
        path: Option<PathBuf>,
        /// The underlying `serde_json` error.
        source: serde_json::Error,
    },
    /// An override could not be applied.
    Merge {
        /// The keyword that caused the error.
        word: String,
        /// Why the override could not be applied.
        message: String,
    },
}

impl fmt::Display for KeywordsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                path: Some(path),
                source,
            } => write!(
                formatter,
                "failed to read keyword JSON from {}: {source}",
                path.display()
            ),
            Self::Io { path: None, source } => {
                write!(formatter, "failed to read keyword JSON: {source}")
            }
            Self::Json {
                path: Some(path),
                source,
            } => write!(
                formatter,
                "failed to parse keyword JSON from {}: {source}",
                path.display()
            ),
            Self::Json { path: None, source } => {
                write!(formatter, "failed to parse keyword JSON: {source}")
            }
            Self::Merge { word, message } => {
                write!(formatter, "failed to merge keyword `{word}`: {message}")
            }
        }
    }
}

impl std::error::Error for KeywordsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Merge { .. } => None,
        }
    }
}

/// A partial replacement, addition, or removal applied by [`merge_keywords`].
///
/// `word` is matched case-insensitively. For a new keyword, `score` and `language` are
/// required; `alias` defaults to `word` and `category` defaults to [`Category::Other`].
///
/// # Examples
///
/// ```
/// use keywords::rsc::{KeywordOverride, Language};
///
/// let addition = KeywordOverride::new("New Term")
///     .with_score(5)
///     .with_language(Language::English);
/// assert_eq!(addition.alias, None);
///
/// let removal = KeywordOverride::new("Old Term").disabled();
/// assert!(removal.disabled);
/// ```
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[non_exhaustive]
pub struct KeywordOverride {
    /// The lookup key and, for additions, the stored word.
    pub word: String,
    /// A replacement score, required for additions.
    pub score: Option<isize>,
    /// A replacement alias, defaulting to `word` for additions.
    pub alias: Option<String>,
    /// A replacement language, required for additions.
    pub language: Option<Language>,
    /// A replacement category, defaulting to [`Category::Other`] for additions.
    pub category: Option<Category>,
    /// Remove a matching base keyword; missing keywords are ignored.
    #[serde(default)]
    pub disabled: bool,
}

impl KeywordOverride {
    /// Create an override for `word` that changes nothing until builders are applied.
    pub fn new(word: impl Into<String>) -> Self {
        Self {
            word: word.into(),
            score: None,
            alias: None,
            language: None,
            category: None,
            disabled: false,
        }
    }

    /// Set the replacement score, required for additions.
    pub fn with_score(mut self, score: isize) -> Self {
        self.score = Some(score);
        self
    }

    /// Set the replacement alias.
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.alias = Some(alias.into());
        self
    }

    /// Set the replacement language, required for additions.
    pub fn with_language(mut self, language: Language) -> Self {
        self.language = Some(language);
        self
    }

    /// Set the replacement category.
    pub fn with_category(mut self, category: impl Into<Category>) -> Self {
        self.category = Some(category.into());
        self
    }

    /// Mark this override as removing the matching base keyword.
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
}

impl Keyword {
    /// Create a keyword whose alias is `word` and whose category is [`Category::Other`].
    pub fn new(word: impl Into<String>, score: isize, language: Language) -> Self {
        let word = word.into();
        Self {
            alias: word.clone(),
            word,
            score,
            language,
            category: Category::Other,
        }
    }

    /// Replace the alias used when presenting this keyword.
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.alias = alias.into();
        self
    }

    /// Replace this keyword's metadata category.
    pub fn with_category(mut self, category: impl Into<Category>) -> Self {
        self.category = category.into();
        self
    }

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
            .split(['-', ' '])
            .map(regex::escape)
            .collect::<Vec<String>>()
            .join(r"(\s|\-)*");
        let ptn = format!(
            r#"(^|\s|\(|\[|\*|'|"|‘|“|「|『|（|\-)+(?i){}(s|ing|al|d|ed|\-[^\s]+)*($|\s|\)|\(|\[|\]|\*|/|!|\?|\.|,|:|;|'|"|’|”|」|』|）)+"#,
            kwd
        );
        ptn
    }
}

/// Load the keyword database embedded in the crate.
///
/// # Panics
///
/// If the embedded JSON cannot be parsed.
pub fn load_keywords() -> Vec<Keyword> {
    serde_json::from_slice(SRC_JSON).expect("Unable to parse json")
}

fn load_json_from_reader<R, T>(mut reader: R) -> Result<T, KeywordsError>
where
    R: Read,
    T: DeserializeOwned,
{
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|source| KeywordsError::Io { path: None, source })?;
    serde_json::from_slice(&bytes).map_err(|source| KeywordsError::Json { path: None, source })
}

fn try_load_json_from_path<T>(path: &Path) -> Result<T, KeywordsError>
where
    T: DeserializeOwned,
{
    let bytes = std::fs::read(path).map_err(|source| KeywordsError::Io {
        path: Some(path.to_path_buf()),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|source| KeywordsError::Json {
        path: Some(path.to_path_buf()),
        source,
    })
}

/// Load a keyword database from a reader without panicking.
///
/// IO and JSON errors are returned separately as [`KeywordsError`].
///
/// # Examples
///
/// ```
/// use keywords::rsc::{Category, KeywordsError, load_keywords_from_reader};
///
/// let json = r#"[{"word":"Term","score":3,"language":"English"}]"#;
/// let keywords = load_keywords_from_reader(json.as_bytes())?;
/// assert_eq!(keywords[0].alias, "Term");
/// assert_eq!(keywords[0].category, Category::Other);
/// # Ok::<(), KeywordsError>(())
/// ```
pub fn load_keywords_from_reader<R: Read>(reader: R) -> Result<Vec<Keyword>, KeywordsError> {
    load_json_from_reader(reader)
}

/// Load a keyword database from a path without panicking.
///
/// The path is retained in both IO and JSON error messages.
///
/// # Examples
///
/// ```no_run
/// use keywords::rsc::load_keywords_from_path;
///
/// let keywords = load_keywords_from_path("keywords.json")?;
/// # Ok::<(), keywords::rsc::KeywordsError>(())
/// ```
pub fn load_keywords_from_path(path: impl AsRef<Path>) -> Result<Vec<Keyword>, KeywordsError> {
    try_load_json_from_path(path.as_ref())
}

/// Load keyword overrides from a reader without panicking.
///
/// # Examples
///
/// ```
/// use keywords::rsc::load_overrides_from_reader;
///
/// let json = r#"[{"word":"Old Term","disabled":true}]"#;
/// let overrides = load_overrides_from_reader(json.as_bytes())?;
/// assert!(overrides[0].disabled);
/// # Ok::<(), keywords::rsc::KeywordsError>(())
/// ```
pub fn load_overrides_from_reader<R: Read>(
    reader: R,
) -> Result<Vec<KeywordOverride>, KeywordsError> {
    load_json_from_reader(reader)
}

/// Load keyword overrides from a path without panicking.
///
/// The path is retained in both IO and JSON error messages.
///
/// # Examples
///
/// ```no_run
/// use keywords::rsc::load_overrides_from_path;
///
/// let overrides = load_overrides_from_path("keyword-overrides.json")?;
/// # Ok::<(), keywords::rsc::KeywordsError>(())
/// ```
pub fn load_overrides_from_path(
    path: impl AsRef<Path>,
) -> Result<Vec<KeywordOverride>, KeywordsError> {
    try_load_json_from_path(path.as_ref())
}

/// Apply additions, partial replacements, and removals to a keyword database.
///
/// Base ordering is retained, and new keywords are appended in first-appearance order.
/// Matching ignores case. When overrides repeat a word, the last override wins.
///
/// # Examples
///
/// ```
/// use keywords::rsc::{
///     load_keywords, merge_keywords, Category, KeywordOverride, Language,
/// };
///
/// let addition = KeywordOverride::new("New Term")
///     .with_score(5)
///     .with_language(Language::English)
///     .with_category(Category::Topic);
/// let keywords = merge_keywords(load_keywords(), vec![addition])?;
/// assert_eq!(keywords.last().unwrap().word, "New Term");
/// # Ok::<(), keywords::rsc::KeywordsError>(())
/// ```
pub fn merge_keywords(
    base: Vec<Keyword>,
    overrides: Vec<KeywordOverride>,
) -> Result<Vec<Keyword>, KeywordsError> {
    let mut override_order = Vec::new();
    let mut overrides_by_word = HashMap::new();
    for keyword_override in overrides {
        let key = keyword_override.word.to_lowercase();
        if !overrides_by_word.contains_key(&key) {
            override_order.push(key.clone());
        }
        overrides_by_word.insert(key, keyword_override);
    }

    let mut base_words = HashSet::new();
    let mut merged = Vec::with_capacity(base.len() + override_order.len());
    for mut keyword in base {
        let key = keyword.word.to_lowercase();
        base_words.insert(key.clone());
        if let Some(keyword_override) = overrides_by_word.get(&key) {
            if keyword_override.disabled {
                continue;
            }
            if let Some(score) = keyword_override.score {
                keyword.score = score;
            }
            if let Some(alias) = &keyword_override.alias {
                keyword.alias.clone_from(alias);
            }
            if let Some(language) = &keyword_override.language {
                keyword.language.clone_from(language);
            }
            if let Some(category) = &keyword_override.category {
                keyword.category.clone_from(category);
            }
        }
        merged.push(keyword);
    }

    for key in override_order {
        if base_words.contains(&key) {
            continue;
        }
        let keyword_override = overrides_by_word
            .remove(&key)
            .expect("override order and map must contain the same words");
        if keyword_override.disabled {
            continue;
        }
        let score = keyword_override.score.ok_or_else(|| KeywordsError::Merge {
            word: keyword_override.word.clone(),
            message: "new keywords require `score`".to_string(),
        })?;
        let language = keyword_override
            .language
            .ok_or_else(|| KeywordsError::Merge {
                word: keyword_override.word.clone(),
                message: "new keywords require `language`".to_string(),
            })?;
        let alias = keyword_override
            .alias
            .unwrap_or_else(|| keyword_override.word.clone());
        merged.push(
            Keyword::new(keyword_override.word, score, language)
                .with_alias(alias)
                .with_category(keyword_override.category.unwrap_or_default()),
        );
    }

    Ok(merged)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Script {
    Ascii,
    Katakana,
    Hiragana,
    Kanji,
    Other,
}

fn script(c: char) -> Script {
    if c.is_ascii_alphanumeric() {
        Script::Ascii
    } else if ('\u{30a0}'..='\u{30ff}').contains(&c) {
        Script::Katakana
    } else if ('\u{3040}'..='\u{309f}').contains(&c) {
        Script::Hiragana
    } else if ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々' {
        Script::Kanji
    } else {
        Script::Other
    }
}

fn joined_token_text(text: &str, tokens: &[(String, Range<usize>)]) -> String {
    let mut joined = String::with_capacity(text.len() + tokens.len().saturating_sub(1));

    for (index, (surface, range)) in tokens.iter().enumerate() {
        if index != 0 {
            let (_, previous_range) = &tokens[index - 1];
            let previous_last = text[previous_range.clone()].chars().next_back();
            let current_first = text[range.clone()].chars().next();
            let rejoins_ascii = previous_range.end == range.start
                && previous_last.is_some_and(|c| c.is_ascii_alphanumeric())
                && current_first.is_some_and(|c| c.is_ascii_alphanumeric());
            if !rejoins_ascii {
                joined.push(' ');
            }
        }
        joined.push_str(surface);
    }

    joined
}

fn side_ok(
    edge: char,
    neighbor: Option<char>,
    after_neighbor: Option<char>,
    boundary: usize,
    boundaries: &HashSet<usize>,
    is_right: bool,
) -> bool {
    let Some(neighbor) = neighbor else {
        return true;
    };
    let edge_script = script(edge);
    let neighbor_script = script(neighbor);

    if edge_script == Script::Ascii {
        if neighbor_script != Script::Ascii {
            return true;
        }
        return is_right && neighbor == 'v' && after_neighbor.is_some_and(|c| c.is_ascii_digit());
    }

    edge_script == Script::Other
        || neighbor_script == Script::Other
        || edge_script != neighbor_script
        || boundaries.contains(&boundary)
}

fn boundary_ok(
    text: &str,
    start: usize,
    mut end: usize,
    word: &str,
    boundaries: &HashSet<usize>,
) -> bool {
    let Some(first) = word.chars().next() else {
        return true;
    };
    let last = word.chars().next_back().unwrap();

    if script(last) == Script::Katakana && last != 'ー' && text[end..].starts_with('ー') {
        end += 'ー'.len_utf8();
    }

    let left_neighbor = text[..start].chars().next_back();
    let mut right_chars = text[end..].chars();
    let right_neighbor = right_chars.next();
    let after_right_neighbor = right_chars.next();

    side_ok(first, left_neighbor, None, start, boundaries, false)
        && side_ok(
            last,
            right_neighbor,
            after_right_neighbor,
            end,
            boundaries,
            true,
        )
}

fn direct_japanese_match(text: &str, word: &str, boundaries: &HashSet<usize>) -> bool {
    text.match_indices(word)
        .any(|(start, matched)| boundary_ok(text, start, start + matched.len(), word, boundaries))
}

/// Return every keyword whose pattern matches `text`, in database order.
///
/// `lang` selects the matching strategy rather than filtering `keywords`: every entry is
/// tried in whichever mode is given. Overlapping entries each report a hit, so sum the
/// scores instead of assuming one hit per concept. Compiled regular expressions are cached
/// by pattern for the lifetime of the process. Japanese mode accepts raw-text occurrences
/// only at script or MeCab-token boundaries, then falls back to matching patterns against
/// tokenised text. English mode matches the patterns directly.
pub fn extract_keywords(text: &str, keywords: &[Keyword], lang: Language) -> Vec<Keyword> {
    let mut extracted_keywords: Vec<Keyword> = Vec::new();

    if lang == Language::English {
        keywords.iter().for_each(|keyword| {
            let re_str = keyword.get_keyword_ptn();
            let re = compiled_regex(&re_str);
            if re.is_match(text) {
                extracted_keywords.push(keyword.clone());
            }
        });
    } else if lang == Language::Japanese {
        let tokens = mecab_tokenize_with_ranges(text);
        let boundaries = tokens
            .iter()
            .flat_map(|(_, range)| [range.start, range.end])
            .collect::<HashSet<_>>();
        let mecabed_text = joined_token_text(text, &tokens);
        keywords.iter().for_each(|keyword| {
            if direct_japanese_match(text, &keyword.word, &boundaries)
                || compiled_regex(&keyword.get_keyword_ptn()).is_match(&mecabed_text)
            {
                extracted_keywords.push(keyword.clone());
            }
        });
    }

    extracted_keywords
}
