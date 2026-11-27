**English** | [日本語](architecture.ja.md)

# How matching works

`extract_keywords(text, &keywords, language)` borrows a keyword slice, tries every entry against the text, and returns clones of the ones that match. The input can therefore be reused for later scans. The `language` argument picks the strategy, not a subset of the database — an English keyword is tested against Japanese text too, and vice versa.

## The English path

Each keyword is compiled into a regular expression, case-insensitively, anchored on word boundaries so a term is not found inside a longer word. Three things happen to the keyword on the way:

- **Metacharacters are escaped.** The `.` in `GPT-5.4` matches a literal dot, so "GPT-5x4" is not a hit.
- **Spaces and hyphens become an optional separator.** `Cyber Attack` matches "Cyber Attack", "Cyber-Attack", and "CyberAttack" alike. One entry covers all the spellings.
- **Common suffixes are allowed.** `Transformer` also matches "transformers", "transforming", "transformed", and hyphenated compounds such as "transformer-like".

Compiled regular expressions are cached by their complete pattern string for the lifetime of the process. Repeated scans therefore reuse the compiled form instead of rebuilding all keyword patterns.

Boundaries are what stop `GPU` from matching inside "GPUSOROBAN". Before a keyword the pattern accepts the start of the text, whitespace, `(`, `[`, `*`, `-`, straight and curly quotes, `「`, `『`, and `（`. After it, it accepts the end of the text, whitespace, brackets, `*`, `/`, `!`, `?`, `.`, `,`, `:`, `;`, straight and curly quotes, `」`, `』`, and `）`. So `Anthropic` matches "Anthropic’s", "[Anthropic's scanner]", and "**Anthropic**", and `JPCERT` matches "JPCERT/CC". A `/` or `.` *before* a keyword is not a boundary, which keeps URL segments such as `www.anthropic.com` from matching.

You can inspect the pattern for any entry:

```rust
let pattern = keyword.get_keyword_ptn();
```

## The Japanese path

Japanese has no spaces, so the text is tokenised once and every token's start and end byte offset is collected as a boundary. Two checks then run for each keyword:

1. Every occurrence in the raw text is tested against script and token boundaries.
2. If none passes, the keyword's regular expression is tried against a joined form of the tokens.

Characters are divided into ASCII alphanumerics, katakana, hiragana, kanji (including `々`), and other characters. A change of script is a valid boundary, so `画像生成|AI` and `サイバー|攻撃` match without requiring a MeCab break. Punctuation and other unclassified characters also form boundaries. Adjacent characters of the same non-ASCII script require a MeCab token boundary: `理研` therefore does not match inside `管理研究`, while the standalone token in `理研が発表した` does. ASCII text is stricter: an ASCII neighbour rejects the occurrence, except that a following lowercase `v` plus a digit is allowed, so `CVSS` matches `CVSSv3.1`.

When a keyword ends in katakana other than `ー`, a following `ー` is included before the right boundary is checked. This treats `サイバーセキュリティー` as a spelling variant of `サイバーセキュリティ` without weakening other katakana boundaries.

The joined token text normally puts one ASCII space between adjacent tokens. It omits that space only when the tokens were adjacent in the source and both touching characters are ASCII alphanumerics. This repairs English words split by MeCab (`AR|M` becomes `ARM`, and `aw|s` becomes `aws`) while preserving a source gap as a separator. The fallback is what lets `エッジ AI` match "エッジAI".

A boundary-checked raw-text hit short-circuits the fallback, so its regular expression is not fetched or compiled. Only the MeCab fallback uses the process-wide pattern cache.

The boundary set is only as detailed as MeCab's tokenisation. If MeCab keeps a compound as one token, a keyword inside that token does not match; for example, `割引` is not found inside a single-token `割引率`.

## The MeCab dictionary

Japanese tokenisation needs a dictionary that is too large to ship inside the crate. Its cache directory is `~/.mecab/dic/`, or `%USERPROFILE%\.mecab\dic\` on Windows. The first call fetches it:

1. If `~/.mecab/dic/unidic-cwj-3_1_1+compact-dual/system.dic.zst` is already a file, it is used as-is.
2. Otherwise a download runs on a dedicated thread with its own async runtime, bounded by a 300-second request timeout, and the caller waits for that thread while a spinner shows the elapsed time.
3. The archive is unpacked into a per-run staging directory under `~/.mecab/dic/`, then renamed into place.
4. Staging directories abandoned by killed runs are swept away on a later call, after an hour has passed.

Renaming rather than unpacking straight to the destination is what makes the install atomic: a reader sees either no dictionary or a complete one, never a half-written file that looks finished. Completeness is judged by the dictionary file itself, so a directory left behind by an interrupted run is replaced rather than trusted.

If the download fails, the error carries the HTTP status or the IO error that caused it, and is also written through the `log` crate.

### Concurrency

The install is safe for a single process. Several processes fetching the dictionary at the same time will not corrupt it — each publishes with a rename, and a copy another process completed is kept rather than overwritten — but two processes recovering from the *same* incomplete directory at the same moment can leave the destination briefly absent, and a third process looking in that instant would fail to load it. Closing that gap entirely would need an inter-process lock, which the crate does not take.

## Embedded data

Two things are compiled into the binary: the keyword database (`rsc.json`) and the MeCab user dictionary (`user_dic.csv`), a list of machine-learning and security terms that keeps MeCab from splitting them apart. Neither needs to be present at runtime. Only the system dictionary is fetched.

To add a user-dictionary word in a checkout, edit `keyword-tools/mecab/dic/user_dic.csv` directly, preserving its headerless CSV format and avoiding duplicates. Rebuild before expecting the tokenizer to see the addition, because the file is embedded at compile time.

## Repository layout

```text
keyword-tools/
  lib.rs                  embedded data and module declarations
  rsc/
    mod.rs                Keyword, Language, Category, load and extract
    rsc.json              the keyword database
  mecab/
    mod.rs                tokeniser, dictionary download and install
    dic/user_dic.csv      the embedded user dictionary
```

The crate builds both a Rust library and a C-compatible dynamic library (`crate-type = ["cdylib", "lib"]`).
