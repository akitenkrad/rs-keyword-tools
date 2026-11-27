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
cargo fmt -p keyword-tools           # Format this crate only
cargo doc --open                     # Generate and view docs
```

Tests require network access on first run (MeCab dictionary download to `~/.mecab/dic/`).

## Architecture

This is a Rust workspace with a single crate (`keyword-tools`) that publishes as library name `keywords`. It provides bilingual (English/Japanese) keyword extraction from text.

**Two modules:**

- **`rsc`** — Keyword database and extraction engine. Loads ~1,000+ keywords from an embedded JSON dataset (`rsc.json`). English extraction uses regex pattern matching (case-insensitive, handles plurals/verb forms). Japanese extraction uses MeCab tokenization then matches against the keyword set.

- **`mecab`** — Japanese morphological analysis via the `vibrato` crate (MeCab-compatible). Downloads and caches a zstd-compressed UniDic dictionary to `~/.mecab/dic/` on first use. Provides a global `Mutex<Worker>` tokenizer initialized lazily. Supports a custom user dictionary (`user_dic.csv`) with 1,000+ ML/AI/security terms.

**Data flow:**
1. `load_keywords()` → deserializes embedded `rsc.json` into `Vec<Keyword>`
2. `extract_keywords(text, &keywords, lang)` → borrows the keyword slice; for English, builds regex per keyword and matches; for Japanese, tokenizes via MeCab then matches surface forms
3. Returns cloned matching `Keyword` structs with score, category, and language metadata

**Key types:** non-exhaustive `Keyword` (construct with `Keyword::new` and its builders), `Language` (English/Japanese), non-exhaustive `Category` (nine built-ins plus `Custom(String)`), `MeCabToken`

## Crate Configuration

- Library name: `keywords` (different from crate name `keyword-tools`)
- Crate types: `["cdylib", "lib"]` — builds both a C-compatible dynamic library and a standard Rust lib
- Edition: 2021, Resolver: 2

## Patterns to Follow

- Static data is embedded via `include_bytes!` / `include_str!` macros
- Lazy initialization with `std::sync::LazyLock` for the MeCab tokenizer and the compiled-regex cache (no `once_cell`)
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
| `score` | Interest weight, currently `-30` ~ `10`. Not a neutral importance rating — see **Scoring** below |
| `language` | `English` or `Japanese` |
| `category` | Free-form string. The built-ins are `MachineLearning`, `NaturalLanguageProcessing`, `Security`, `Organization`, `ComputerVision`, `Item`, `Topic`, `Task`, `Other`; other non-empty names become `Custom` |

**Scoring:**

The score is an *interest weight* used to rank and filter articles, not a neutral measure of a term's importance. Summing the scores of every keyword found in an article separates signal from noise, which is why negative scores exist.

| Score | Meaning | Examples |
|-------|---------|----------|
| `10` | Core interests: AI security, anomaly detection, multi-agent / social simulation, LLMs, AI agents, AI safety and interpretability. Also current-generation frontier model names | `Anomaly Detection`, `Prompt Injection`, `Agent Skills`, `Opinion Dynamics`, `GPT-6.2 Astra`, `能動的サイバー防御` |
| `5`–`8` | Strongly related technical terms, security operations, notable tools, the previous model generation | `Zero Trust`, `vLLM`, `EDR`, `STIX`, `Claude Opus 5` (8) |
| `6` | General NLP / ML tasks and methods — kept, but no longer core | `Named Entity Recognition`, `Machine Translation`, `Transfer Learning`, `LSTM` |
| `5` | Computer vision, XR, media generation; historical malware kept for reference | `Object Detection`, `Virtual Reality`, `Video Generation`, `ILOVEYOU` |
| `1`–`4` | Peripheral technical terms, companies, hardware; models two or more generations old | `Microsoft`, `TSMC`, `CVE`, `GPT-4` (3), `Llama 3` (2) |
| `0` | Neutral or too generic to weight | `Benchmark`, `Machine Learning`, `Dataset` |
| negative | Noise to suppress: shopping, gadget reviews, games, entertainment, listicles, consumer news | `ねとらぼ` (-30), `買いもの` (-16), `3選` (-10), `発売` (-8), `G-STAR` (-8), `PS5` (-6) |

Calibrate a new entry against existing neighbours in the same area rather than introducing a new scale.

- **Keep English and Japanese forms of one concept at the same score** (`AI Security` / `AIセキュリティ`, `Jailbreak` / `ジェイルブレイク`).
- **Short acronyms that collide with ordinary words or other acronyms stay low** (`MT`, `MR`, `KD`, `APT`, `SOAR` at 1–3); put the weight on the unambiguous long form instead.
- **When a new model generation ships, move the previous one down**: current generation 10, previous 6–8, older 2–4. Review this on every keyword pass.

**Steps to add a keyword:**
1. Find the correct insertion point in `keyword-tools/rsc/rsc.json`
2. Add the entry with proper JSON formatting (trailing comma on previous entry)
3. Run `cargo test --lib` to verify

To add a MeCab user-dictionary word, edit `keyword-tools/mecab/dic/user_dic.csv` directly, preserve its headerless CSV row format, avoid duplicates, and rebuild. There is no public API that edits this repository file.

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
