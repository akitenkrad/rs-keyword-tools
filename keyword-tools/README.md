<p align="center"><img src="https://raw.githubusercontent.com/akitenkrad/rs-keyword-tools/v2.1.0/docs/assets/hero.svg" width="100%"></p>

[![CircleCI](https://dl.circleci.com/status-badge/img/circleci/X1fiE4koKU88Z9sKwWoPAH/D8z2Q2gapEqvFmMEfhA7cE/tree/main.svg?style=svg)](https://dl.circleci.com/status-badge/redirect/circleci/X1fiE4koKU88Z9sKwWoPAH/D8z2Q2gapEqvFmMEfhA7cE/tree/main)

**English** | [日本語](https://github.com/akitenkrad/rs-keyword-tools/blob/v2.1.0/README.ja.md)

# keyword-tools

Scans a piece of text and returns the keywords it contains, each with a score. English is matched by pattern; Japanese is tokenised with MeCab first, so terms are found on word boundaries rather than by naive substring search. The crate ships with a curated database of 2,134 terms covering machine learning, NLP, computer vision, security, and the organisations around them — or you can supply your own.

## Install

```bash
cargo add keyword-tools
```

Requires Rust 1.88 or later. The crate name is `keyword-tools`; the library it exposes is `keywords`.

On its first Japanese tokenisation the crate downloads a MeCab dictionary (about 66 MB) to `~/.mecab/dic/` and caches it there, so that one call needs network access. On Windows, that directory is `%USERPROFILE%\.mecab\dic\`.

## Quick start

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let keywords = load_keywords();
let text = "Large Language Models improved Text Summarization and Machine Translation.";

let found = extract_keywords(text, &keywords, Language::English);
let total: isize = found.iter().map(|k| k.score).sum();

println!("{} keywords, total score {}", found.len(), total);
```

Japanese works the same way, with `Language::Japanese`:

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let text = "生成AIの活用が進む一方、プロンプトインジェクションへの対策が課題となっている。";
let keywords = load_keywords();
let found = extract_keywords(text, &keywords, Language::Japanese);
```

## Your own keywords

Replace the bundled database with a file in the same format, or layer a small file of additions, score changes, and removals on top of it. `category` and `alias` may be omitted.

```rust
use keywords::rsc::{load_keywords, load_overrides_from_path, merge_keywords};

let overrides = load_overrides_from_path("my-keywords.json")?;
let keywords = merge_keywords(load_keywords(), overrides)?;
```

See [Keyword database](https://github.com/akitenkrad/rs-keyword-tools/blob/v2.1.0/docs/keywords.md) for both file formats.

## Documentation

- [Library API](https://github.com/akitenkrad/rs-keyword-tools/blob/v2.1.0/docs/library.md) — types, functions, and the MeCab tokeniser
- [Keyword database](https://github.com/akitenkrad/rs-keyword-tools/blob/v2.1.0/docs/keywords.md) — the JSON format, the score scale, and how to use your own file
- [How matching works](https://github.com/akitenkrad/rs-keyword-tools/blob/v2.1.0/docs/architecture.md) — the English and Japanese paths, and how the dictionary is fetched and cached
- [Migrating to 2.0](https://github.com/akitenkrad/rs-keyword-tools/blob/v2.1.0/docs/migration-2.0.md) — breaking API changes and their replacements

## License

MIT. See [LICENSE](https://github.com/akitenkrad/rs-keyword-tools/blob/v2.1.0/LICENSE).
