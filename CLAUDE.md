# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Development Commands

```bash
cargo build                          # Debug build
cargo build --release                # Release build
cargo test                           # Run all tests
cargo test --lib                     # Library tests only
cargo test <test_name>               # Run a single test by name
cargo clippy                         # Lint
cargo fmt                            # Format code
cargo doc --open                     # Generate and view docs
```

Tests require network access on first run (MeCab dictionary download to `~/.mecab/dic/`).

## Architecture

This is a Rust workspace with a single crate (`keyword-tools`) that publishes as library name `keywords`. It provides bilingual (English/Japanese) keyword extraction from text.

**Two modules:**

- **`rsc`** — Keyword database and extraction engine. Loads ~1,000+ keywords from an embedded JSON dataset (`rsc.json`). English extraction uses regex pattern matching (case-insensitive, handles plurals/verb forms). Japanese extraction uses MeCab tokenization then matches against the keyword set.

- **`mecab`** — Japanese morphological analysis via the `vibrato` crate (MeCab-compatible). Downloads and caches a zstd-compressed IPAdic dictionary to `~/.mecab/dic/` on first use. Provides a global `Mutex<Worker>` tokenizer initialized lazily. Supports a custom user dictionary (`user_dic.csv`) with 1,000+ ML/AI/security terms.

**Data flow:**
1. `load_keywords()` → deserializes embedded `rsc.json` into `Vec<Keyword>`
2. `extract_keywords(text, keywords, lang)` → for English, builds regex per keyword and matches; for Japanese, tokenizes via MeCab then matches surface forms
3. Returns matched `Keyword` structs with score, category, and language metadata

**Key types:** `Keyword`, `Language` (English/Japanese), `Category` (MachineLearning, NLP, Security, Organization, ComputerVision, Item, Topic, Task, Other), `MeCabToken`

## Crate Configuration

- Library name: `keywords` (different from crate name `keyword-tools`)
- Crate types: `["cdylib", "lib"]` — builds both a C-compatible dynamic library and a standard Rust lib
- Edition: 2021, Resolver: 2

## Patterns to Follow

- Static data is embedded via `include_bytes!` / `include_str!` macros
- Lazy initialization with `once_cell::sync::Lazy` for the MeCab tokenizer
- Keyword regex patterns are built dynamically in `get_keyword_ptn()` — handles word boundaries, plurals, hyphenated variants
- The `rsc.json` format: array of objects with fields `word`, `alias`, `score`, `language`, `category`
- User dictionary CSV format: `word,1000,1000,0,Custom Noun,reading`

## Adding Keywords

Keywords are stored in `keyword-tools/rsc/rsc.json` in alphabetical order.

**Entry format:**
```json
{
    "category": "Topic",
    "language": "English",
    "word": "KeywordName",
    "alias": "KeywordName",
    "score": 3
}
```

**Fields:**
| Field | Description |
|-------|-------------|
| `word` | The keyword to match (case-insensitive for English) |
| `alias` | Display name (usually same as word) |
| `score` | Importance: 1 (low) ~ 10 (high). Frameworks/tools typically 1-3, core concepts 10 |
| `language` | `English` or `Japanese` |
| `category` | One of: `MachineLearning`, `NaturalLanguageProcessing`, `Security`, `Organization`, `ComputerVision`, `Item`, `Topic`, `Task`, `Other` |

**Steps to add a keyword:**
1. Find the correct insertion point in `keyword-tools/rsc/rsc.json`
2. Add the entry with proper JSON formatting (trailing comma on previous entry)
3. Run `cargo test --lib` to verify

**Sorting order:**
- **English keywords** — Alphabetical order (A-Z, case-insensitive)
- **Japanese katakana/hiragana** — 五十音順 (あ→ん, ア→ン)
- **Japanese kanji** — Unicode code point order (NOT reading-based)

Kanji sorting examples (by Unicode code point):
| Kanji | Code Point | Order |
|-------|------------|-------|
| 宇 | U+5B87 | earlier |
| 家 | U+5BB6 | ↓ |
| 富 | U+5BCC | ↓ |
| 対 | U+5BFE | ↓ |
| 集 | U+96C6 | ↓ |
| 電 | U+96FB | later |

To find a kanji's code point: `printf '%04X\n' "'漢"` (bash) or search online.

**Category guidelines:**
- `Topic` — Frameworks, libraries, tools (React, PyTorch, Bevy)
- `Organization` — Companies, institutions (Google, OpenAI)
- `MachineLearning` — ML concepts, algorithms (Gradient Descent, Bias)
- `NaturalLanguageProcessing` — NLP-specific terms (BERT, Tokenization)
- `ComputerVision` — CV-specific terms (YOLO, Object Detection)
- `Security` — Security-related terms (Encryption, Vulnerability)

## CI

CircleCI (external pipeline, not checked into repo).
