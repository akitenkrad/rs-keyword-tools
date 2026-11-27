**English** | [日本語](library.ja.md)

# Library API

Everything lives under the `keywords` library name, in two modules: `keywords::rsc` for keyword extraction and `keywords::mecab` for Japanese tokenisation.

## `keywords::rsc`

### Loading keywords

```rust
use keywords::rsc::{load_keywords, load_keywords_from_rsc};

// The database bundled with the crate.
let keywords = load_keywords();

// Your own file, in the same JSON format.
let keywords = load_keywords_from_rsc("path/to/keywords.json");
```

`load_keywords()` deserialises a JSON document embedded at compile time, so it needs no files at runtime. `load_keywords_from_rsc()` reads the path you give it. Both panic if the JSON cannot be parsed.

For an external database in an application, prefer the non-panicking loader:

```rust
use keywords::rsc::{try_load_keywords_from_path, KeywordsError};

fn main() -> Result<(), KeywordsError> {
    let keywords = try_load_keywords_from_path("path/to/keywords.json")?;
    Ok(())
}
```

`load_keywords_from_reader(reader)` provides the same validation for any `std::io::Read`. Both functions return `KeywordsError::Io` or `KeywordsError::Json`; path-based errors include the path. An external keyword may omit `alias` (it defaults to `word`) and `category` (it defaults to `Other`), while `word`, `score`, and `language` remain required.

To keep the bundled database and add, replace, or disable selected terms, load an override file and merge it:

```rust
use keywords::rsc::{
    load_keywords, merge_keywords, try_load_overrides_from_path, KeywordsError,
};

fn main() -> Result<(), KeywordsError> {
    let overrides = try_load_overrides_from_path("path/to/keyword-overrides.json")?;
    let keywords = merge_keywords(load_keywords(), overrides)?;
    Ok(())
}
```

Overrides match `word` case-insensitively. Existing entries retain unspecified fields, `disabled: true` removes a match, and complete new entries are appended after the bundled entries. `load_overrides_from_reader(reader)` accepts an override array from another reader.

A command-line application can accept `--keywords <path>` (or an environment variable), call `try_load_keywords_from_path` when it is set, and otherwise fall back to `load_keywords()`.

### Extracting keywords

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let text = "Large Language Models improved Text Summarization and Machine Translation.";
let found = extract_keywords(text, load_keywords(), Language::English);

for keyword in &found {
    println!("{} ({:?}) score {}", keyword.word, keyword.category, keyword.score);
}
```

`extract_keywords` returns every keyword whose pattern matches, in the order they appear in the database. A term can be reported more than once when the database holds overlapping entries — `Model Inversion` and `Model Inversion Attack` both match the same phrase, for instance — so sum the scores rather than assuming one hit per concept.

Compiled regular expressions are cached by pattern for the lifetime of the process, so later scans do not compile the same keyword patterns again.

Note that it takes the keyword list **by value**. Call `load_keywords()` again, or clone the vector, if you need to scan a second text:

```rust
let first = extract_keywords(text_a, load_keywords(), Language::English);
let second = extract_keywords(text_b, load_keywords(), Language::English);
```

The `Language` argument selects the matching strategy, not a filter over the database: every entry is tried in whichever mode you pass. Japanese mode checks raw occurrences against script and MeCab-token boundaries before using a tokenised regular-expression fallback; English mode is unchanged. See [How matching works](architecture.md).

### Types

```rust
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
```

`Keyword` derives `Clone`, `Debug`, `PartialEq`, `Serialize`, and `Deserialize`. The fields are described in [Keyword database](keywords.md).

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

`add_word_to_user_dic(word)` appends a word to the relative path `keyword-tools/mecab/dic/user_dic.csv`, intended for a process started at the workspace root. If that file exists, duplicate detection reads its current contents; if it does not, duplicate detection falls back to the dictionary embedded in the running binary. A missing final newline is repaired before appending, and CSV escaping keeps words containing commas in one field. New rows use the existing format:

```text
"word",1000,1000,0,"Custom Noun","word"
```

The addition takes effect on the next build rather than immediately because the dictionary is embedded at compile time.

## Errors and panics

The `try_load_*`, `load_*_from_reader`, and `merge_keywords` APIs return `KeywordsError` instead of panicking. The legacy `load_keywords_from_rsc` function still panics on file or JSON errors, and `load_keywords` panics if the embedded JSON is invalid.

MeCab setup still uses panic for unrecoverable initialisation failures. A download that fails includes the HTTP status or IO error that caused it, and the same message is written through the `log` crate, so installing a logger surfaces it even where stderr is not collected.

Because the tokeniser is a lazily initialised static, a panic during initialisation poisons it for the rest of the process: a later call cannot retry, and reports that the value was poisoned. Restart the process once the underlying problem — no network, a proxy in the way, a full disk — is resolved.
