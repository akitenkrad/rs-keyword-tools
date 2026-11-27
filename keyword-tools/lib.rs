//! Keyword extraction for English and Japanese text.
//!
//! [`rsc`] scans a text and returns the keywords it contains, each carrying a score.
//! English is matched by pattern. Japanese is matched on word boundaries: a term found in
//! the raw text counts only where it starts and ends at a change of script or a [`mecab`]
//! token boundary, and the tokenised text is then tried with the same patterns.
//! Compiled keyword patterns are cached for the lifetime of the process.
//!
//! ```no_run
//! use keywords::rsc::{extract_keywords, load_keywords, Language};
//!
//! let text = "Large Language Models improved Text Summarization.";
//! let found = extract_keywords(text, load_keywords(), Language::English);
//! let total: isize = found.iter().map(|k| k.score).sum();
//! ```
//!
//! A database of 2,134 terms is embedded in the crate. External databases can replace it
//! through [`rsc::try_load_keywords_from_path`], or [`rsc::merge_keywords`] can add,
//! replace, and disable individual entries using [`rsc::KeywordOverride`].
//!
//! ```no_run
//! use keywords::rsc::{load_keywords, merge_keywords, try_load_overrides_from_path};
//!
//! let overrides = try_load_overrides_from_path("keyword-overrides.json")?;
//! let keywords = merge_keywords(load_keywords(), overrides)?;
//! # Ok::<(), keywords::rsc::KeywordsError>(())
//! ```
//!
//! The legacy [`rsc::load_keywords_from_rsc`] loader remains available and panics on
//! read or parse failure. The first Japanese tokenisation downloads a MeCab dictionary
//! (about 66 MB) to `~/.mecab/dic/` and caches it there. On Windows, that directory is
//! `%USERPROFILE%\.mecab\dic\`.

pub mod mecab;
pub mod rsc;

const SRC_JSON: &[u8] = include_bytes!("rsc/rsc.json");
const MECAB_DIC: &str = "unidic-cwj-3_1_1+compact-dual/system.dic.zst";
const MECAB_USER_DIC: &str = include_str!("mecab/dic/user_dic.csv");
