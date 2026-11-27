**English** | [日本語](library.ja.md)

# Library API

Everything lives under the `keywords` library name, in two modules: `keywords::rsc` for keyword extraction and `keywords::mecab` for Japanese tokenisation.

## `keywords::rsc`

### Loading keywords

```rust
use keywords::rsc::{load_keywords, load_keywords_from_path, KeywordsError};

// The database bundled with the crate.
let keywords = load_keywords();

// Your own file, in the same JSON format.
fn main() -> Result<(), KeywordsError> {
    let keywords = load_keywords_from_path("path/to/keywords.json")?;
    Ok(())
}
```

`load_keywords()` deserialises JSON embedded at compile time, so it needs no files at runtime. `load_keywords_from_path(path)` and `load_keywords_from_reader(reader)` return `KeywordsError::Io` or `KeywordsError::Json` rather than panicking; path-based errors include the path. An external keyword may omit `alias` (it defaults to `word`) and `category` (it defaults to `Other`), while `word`, `score`, and `language` remain required. An explicit `null` is not the same as omission and remains an error for these fields, preserving the 1.1 behaviour.

To keep the bundled database and add, replace, or disable selected terms, load an override file and merge it:

```rust
use keywords::rsc::{
    load_keywords, load_overrides_from_path, merge_keywords, KeywordsError,
};

fn main() -> Result<(), KeywordsError> {
    let overrides = load_overrides_from_path("path/to/keyword-overrides.json")?;
    let keywords = merge_keywords(load_keywords(), overrides)?;
    Ok(())
}
```

Overrides match `word` case-insensitively. Existing entries retain unspecified fields, `disabled: true` removes a match, and complete new entries are appended after the bundled entries. `load_overrides_from_reader(reader)` accepts an override array from another reader.

A command-line application can accept `--keywords <path>` (or an environment variable), call `load_keywords_from_path` when it is set, and otherwise fall back to `load_keywords()`.

### Extracting keywords

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let text = "Large Language Models improved Text Summarization and Machine Translation.";
let keywords = load_keywords();
let found = extract_keywords(text, &keywords, Language::English);

for keyword in &found {
    println!("{} ({:?}) score {}", keyword.word, keyword.category, keyword.score);
}
```

`extract_keywords` returns every keyword whose pattern matches, in the order they appear in the database. A term can be reported more than once when the database holds overlapping entries — `Model Inversion` and `Model Inversion Attack` both match the same phrase, for instance — so sum the scores rather than assuming one hit per concept.

Compiled regular expressions are cached by pattern for the lifetime of the process, so later scans do not compile the same keyword patterns again.

The keyword list is borrowed as a slice. You can therefore scan multiple texts with the same database; matched `Keyword` values are cloned into each result:

```rust
let keywords = load_keywords();
let first = extract_keywords(text_a, &keywords, Language::English);
let second = extract_keywords(text_b, &keywords, Language::English);
```

The `Language` argument selects the matching strategy, not a filter over the database: every entry is tried in whichever mode you pass. Japanese mode checks raw occurrences against script and MeCab-token boundaries before using a tokenised regular-expression fallback; English mode is unchanged. See [How matching works](architecture.md).

### Types

```rust
#[non_exhaustive]
pub struct Keyword {
    pub word: String,
    pub alias: String,
    pub score: isize,
    pub language: Language,
    pub category: Category,
}

pub enum Language {
    English,
    Japanese,
}

#[non_exhaustive]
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
    Custom(String),
}
```

`Keyword` and `Category` are non-exhaustive. Construct keywords with `Keyword::new(word, score, language)`, which defaults `alias` to `word` and `category` to `Other`, and customise them with `with_alias` and `with_category`:

```rust
use keywords::rsc::{Category, Keyword, Language};

let keyword = Keyword::new("Prompt Injection", 10, Language::English)
    .with_alias("Prompt injection")
    .with_category(Category::Security);
```

The nine built-in category names are the variants shown above except `Custom`. Any other non-empty string becomes `Category::Custom`; matching is exact and case-sensitive after surrounding whitespace is trimmed. An empty string is rejected in JSON and maps to `Other` through `From`/`FromStr`. `as_str()` and `Display` return the stored name. Equality and hashing compare that name, so `Category::Custom("Security".into())` equals `Category::Security` and occupies the same hash-set entry. Because the enum is non-exhaustive, downstream `match` expressions need a wildcard arm.

`KeywordOverride` is also non-exhaustive; build it with `KeywordOverride::new(word)` and `with_score`, `with_alias`, `with_language`, `with_category`, and `disabled`.

`Language` implements `Copy`, `Eq`, and `Hash`. The fields are described in [Keyword database](keywords.md).

`Keyword::get_keyword_ptn()` returns the regular expression built for that keyword, which is useful when you want to understand why something did or did not match.

## `keywords::mecab`

### Tokenising Japanese

```rust
use keywords::mecab::mecab_tokenize;

for token in mecab_tokenize("東京都に住んでいます") {
    println!("{} / {} / {}", token.surface, token.pos1, token.pos2);
}
```

```text
東京 / 名詞 / 固有名詞
都 / 名詞 / 普通名詞
に / 助詞 / 格助詞
```

```rust
pub struct MeCabToken {
    pub surface: String,
    pub pos1: String,
    pub pos2: String,
    pub feature: String,
}
```

`surface` is the text as it appeared; `pos1` and `pos2` are the first two levels of the part-of-speech tag, and `feature` is the third field of the MeCab feature string.

The first call initialises the tokeniser, which downloads and unpacks the dictionary to `~/.mecab/dic/` if it is not already cached. On Windows, that directory is `%USERPROFILE%\.mecab\dic\`. Later calls reuse it. The tokeniser is held behind a mutex, and each call keeps that lock from resetting the sentence through collecting all tokens, so concurrent callers serialise without mixing their text.

### User dictionary

The crate embeds a user dictionary of over a thousand machine-learning and security terms so that MeCab keeps them together as single tokens instead of splitting them.

To add a word in a repository checkout, edit `keyword-tools/mecab/dic/user_dic.csv` directly. Keep its headerless CSV format:

```text
"word",1000,1000,0,"Custom Noun","word"
```

CSV-escape fields when necessary and avoid duplicate rows. The addition takes effect on the next build rather than immediately because the dictionary is embedded at compile time.

## Errors and panics

The path loaders, `load_*_from_reader`, and `merge_keywords` return `KeywordsError` instead of panicking. `load_keywords` panics only if the JSON embedded in the crate is invalid.

MeCab setup still uses panic for unrecoverable initialisation failures. A download that fails includes the HTTP status or IO error that caused it, and the same message is written through the `log` crate, so installing a logger surfaces it even where stderr is not collected.

Because the tokeniser is a lazily initialised static, a panic during initialisation poisons it for the rest of the process: a later call cannot retry, and reports that the value was poisoned. Restart the process once the underlying problem — no network, a proxy in the way, a full disk — is resolved.
