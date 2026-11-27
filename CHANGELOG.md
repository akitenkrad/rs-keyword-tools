# Changelog

## 2.1.0

### Behaviour change

- **English matching accepts typographic and Markdown punctuation as keyword boundaries.** Curly quotes, square brackets, `*`, and the Japanese brackets `「」『』（）` now count on both sides, and `/`, `!`, and `?` count after a keyword. Before this, `Anthropic` did not match "Anthropic’s", "[Anthropic's scanner]", or "**Anthropic**", and `JPCERT` did not match "JPCERT/CC", so English text from feeds and Markdown lost hits that a reader would count. A `/` or `.` before a keyword is still not a boundary, so URL segments do not start matching. Only `Language::English` results change; on 2,000 news articles, `Language::Japanese` results were identical to 2.0.0.

## 2.0.0

Start with the [2.0 migration guide](docs/migration-2.0.md) for before-and-after examples.

### Breaking

1. **Categories are now open-ended strings.** `Category` is non-exhaustive and adds `Custom(String)`; parsing an unknown, non-empty category now preserves it instead of failing. Exact, case-sensitive names select one of the nine built-ins, surrounding whitespace is trimmed, and an empty JSON string remains invalid. Add a wildcard arm to `match` expressions and use `as_str()` when code needs the stored name. This lets applications extend the taxonomy without waiting for a crate release or losing names during a JSON round trip.
2. **`Keyword` is non-exhaustive and must be created through its constructor outside this crate.** Replace struct literals with `Keyword::new(word, score, language)`, then use `with_alias` and `with_category` as needed. The constructor defaults the alias to the word and the category to `Other`. `KeywordOverride` is non-exhaustive as well: build it with `KeywordOverride::new(word)` and the `with_score`, `with_alias`, `with_language`, `with_category`, and `disabled` builders. Override JSON files are unaffected. This leaves room to add fields to either type without another source-breaking struct-literal change.
3. **`extract_keywords` now borrows the keyword slice.** Pass `&keywords` instead of moving or cloning a vector. Matching, result order, and returned values are unchanged; matched keywords are still cloned. Borrowing makes repeated scans possible without reloading or cloning the entire database.
4. **Loading and MeCab maintenance APIs were simplified.** Rename `try_load_keywords_from_path` to `load_keywords_from_path` and `try_load_overrides_from_path` to `load_overrides_from_path`. The old names and the panicking `load_keywords_from_rsc` were removed. `mecab::add_word_to_user_dic` was also removed; edit `keyword-tools/mecab/dic/user_dic.csv` directly and rebuild instead. One fallible naming scheme avoids implying that the remaining loaders panic, while direct CSV maintenance makes the actual persistent data change explicit.

## 1.1.0

No public function signature changed, but Japanese matching results did. Treat it as a fix for false positives; pin `=1.0.0` if you depend on the old Japanese hits.

### Behaviour change

- **Japanese matching now requires script or MeCab-token boundaries instead of accepting every raw substring.** Applications that depend on exact `Language::Japanese` hits or scores are affected: in a 2,000-article evaluation, hits changed for 1,423 articles. The new boundaries remove false positives such as `au` in English prose, `MT` in `GMT`, `KD` in `KDDI`, and `レビュー` in `プレビュー`. Rejoining adjacent ASCII token fragments can also add intended hits, such as `Agent`-family patterns in `Agents`. This change reduces the false positives produced by boundary-free substring matching.

### Added

- Fallible path and reader APIs for external keyword and override JSON, with typed IO and JSON errors that retain path and serde context. Applications can now report configuration failures instead of relying on the panicking legacy loader.
- `KeywordOverride` and `merge_keywords` support case-insensitive additions, partial replacements, and disabling bundled entries. This lets applications customise the embedded database without copying and maintaining the full JSON file.

### Fixed

- MeCab dictionary caching now resolves the user's home directory with `std::env::home_dir()` and constructs paths with `Path::join`. Reading only `HOME` caused tokenizer initialisation to panic on Windows, where the home directory is normally provided through `USERPROFILE` instead.
- Concurrent `mecab_tokenize` calls now hold one worker lock across sentence reset, tokenisation, and token collection. Taking three separate locks allowed another caller to replace the sentence between phases, so a call could return tokens from someone else's text.
- Headerless MeCab user-dictionary CSV is now read with headers disabled, preserving its first entry instead of treating it as column names.
- `add_word_to_user_dic` now targets `keyword-tools/mecab/dic/user_dic.csv` from the workspace root, writes the same escaped `"word",1000,1000,0,"Custom Noun","word"` format as existing rows, consults an existing on-disk dictionary before the embedded fallback, and repairs a missing final newline. The old path did not exist in this workspace, the unescaped format broke words containing commas, and compile-time-only duplicate checks could append a word twice in one checkout.

### Changed

- The keyword database gained 270 entries and now holds 2,134. The additions cover models released since August 2026 (GPT-6, Claude 5.5, Fable 5.1/5.2, Mythos, Gemini 4), agent tooling (Agent Skills, harness engineering, `CLAUDE.md`/`AGENTS.md`, Claude Ship), AI security benchmarks and attacks (AgentDojo, HarmBench, memory and skill poisoning, LLMjacking), intrusion detection and threat intelligence, social simulation (agent-based models, opinion dynamics, silicon samples), and game and gadget noise terms at negative scores.
- 510 existing scores changed, and entries at 10 fell from 730 to 317 so that the top weight again marks current core interests. English and Japanese forms of the same concept now agree (`AI Security` and `ジェイルブレイク` 5 → 10, `異常検知` 6 → 10, `Model Context Protocol` 6 → 10), and agent tool use is weighted as a core topic (`Tool Use`, `Function Calling` → 8). General NLP and ML tasks stay in the database at 6 (`Named Entity Recognition`, `Machine Translation`, `Transfer Learning`); computer vision, XR, media generation, and historical malware moved to 5; superseded models dropped to 2–4 (`GPT-4` 3, `Llama 3` 2, `Claude Opus 4.5` 4) and the previous generation to 6–8 (`Claude Opus 5` 8, `GPT-5.6` 7). Short acronyms that collide with ordinary words were lowered (`MT`, `MR`, `KD`, `CAV` → 3, `DoS` → 6). Entries clearly mis-scored at 10 were corrected (`3D Print`, `3D Printer` → -2, `Falcom` → -5, `Alder Lake` → 1). Negative weights that also pushed down AI articles were softened (`価格` -6 → -2, `比較` -2 → -1, `Amazon` -4 → -1, `Apple` -3 → -1), and `レビュー` moved from -7 to -3 with `Code Review` and `コードレビュー` added at 8 so that code-review articles are no longer pushed down. `NTT` rose from -4 to 2, and `Open AI` and `Google DeepMind` to 5.
- Compiled keyword regular expressions are cached by pattern for the lifetime of the process, avoiding the cost of rebuilding all 2,134 patterns on every extraction. Japanese boundary-checked direct matches run first and avoid even fetching the corresponding regular expression.
- Dependencies were tightened without changing the MSRV: `zstd` moved to 0.14, Tokio now enables only its `rt` feature directly, `once_cell` was replaced with `std::sync::LazyLock`, and unused `async-once-cell`, `serde_derive`, and `tokio-test` declarations were removed. This reduces direct dependency surface and avoids enabling Tokio components the crate does not use.
- The xz decoder for the dictionary download moved from `xz2`, which is no longer maintained, to `liblzma`, its maintained fork. The API is the same and it bundles a current xz release.

## 1.0.0

The first stable release. No public function signature changed since 0.1.0, but matching results and the minimum toolchain did, so pin `0.1` if you depend on the old behaviour.

### Breaking

- **Minimum supported Rust version is now 1.88**, raised by transitive dependencies (`time` via `vibrato`, the `icu_*` crates via `reqwest`).
- **`reqwest` 0.13 makes rustls the TLS backend** instead of native-tls. The platform verifier still reads the OS trust store, so custom CAs keep working, and Linux builds no longer need OpenSSL.
- **Keyword patterns now escape regular expression metacharacters.** The `.` in a keyword such as `GPT-5.4` used to match any character, so "GPT-5x4" counted as a hit; it now matches a literal dot. Texts that relied on the looser behaviour will report fewer keywords.
- **Many scores changed.** Short acronyms that collide with ordinary words (`APT`, `SOAR`, `AGI`, `PPO`, `IPA`, `MDR`, `NDR`, `Akira`, `Kimi`, `理研`) dropped to 1, with the weight moved onto the unambiguous long form. Totals computed from the bundled database will differ.

### Fixed

- Japanese tokenisation no longer deadlocks under a current-thread async runtime. The dictionary download ran as a task spawned onto the caller's runtime while the same thread blocked waiting for it, so the task was never polled and the call waited out a 300-second timeout with no explanation.
- A failed download now reports the HTTP status or IO error that caused it. Without `error_for_status()` an error response body went to the xz decoder and surfaced as "failed to iterate over archive"; the async path lost the cause entirely with its `JoinHandle`.
- The dictionary is unpacked into a staging directory and renamed into place, so an interrupted run no longer leaves a half-written dictionary that the next start accepts because the path exists. A leftover directory is now replaced rather than trusted, and staging directories abandoned by killed runs are swept away.
- 31 duplicate entries that scored the same text twice were removed, along with `Weymo`, a misspelling of `Waymo` that could never match.

### Added

- 401 keyword entries covering 2025-2026 developments — frontier models, world models, interpretability, agent security, SOC tooling, semiconductors, and Japanese institutions — plus shopping and gadget noise terms at negative scores. The database now holds 1,864 entries, up from 1,491.
- `Network Detection and Response`, `Managed Detection and Response`, `Security Orchestration`, `Akira Ransomware`, and `Advanced Persistent Threat` as unambiguous long forms for acronyms that were scored down.
- Documentation: a restructured README in English and Japanese, `docs/` covering the library API, the keyword database format, and how matching works, and rustdoc across the public API.

### Changed

- Dependency requirements use caret rather than `>=` bounds, so a future breaking release of a dependency no longer enters downstream builds unannounced.
- The score scale is documented as what it is: an interest weight from -30 to 10, where negative values mark terms to suppress. It was previously described as a 1-10 importance rating.

## 0.1.0

Initial release.
