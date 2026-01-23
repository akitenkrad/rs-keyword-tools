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

## CI

CircleCI (external pipeline, not checked into repo).
