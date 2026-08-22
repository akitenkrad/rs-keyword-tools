//! Keyword extraction for English and Japanese text.
//!
//! [`rsc`] scans a text and returns the keywords it contains, each carrying a score.
//! English is matched by pattern; Japanese is tokenised with [`mecab`] first so that terms
//! are found on word boundaries rather than by substring search.
//!
//! ```no_run
//! use keywords::rsc::{extract_keywords, load_keywords, Language};
//!
//! let text = "Large Language Models improved Text Summarization.";
//! let found = extract_keywords(text, load_keywords(), Language::English);
//! let total: isize = found.iter().map(|k| k.score).sum();
//! ```
//!
//! A database of 1,864 terms is embedded in the crate; [`rsc::load_keywords_from_rsc`]
//! loads your own instead. The first Japanese tokenisation downloads a MeCab dictionary
//! (about 66 MB) to `~/.mecab/dic/` and caches it there.

pub mod mecab;
pub mod rsc;

const SRC_JSON: &'static [u8] = include_bytes!("rsc/rsc.json");
const MECAB_DIC: &'static str = "unidic-cwj-3_1_1+compact-dual/system.dic.zst";
const MECAB_USER_DIC: &'static str = include_str!("mecab/dic/user_dic.csv");
