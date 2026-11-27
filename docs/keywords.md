**English** | [日本語](keywords.ja.md)

# Keyword database

The database is a JSON array. Each element describes one keyword:

```json
[
  {
    "category": "Topic",
    "language": "English",
    "word": "Edge AI",
    "alias": "Edge AI",
    "score": 10
  }
]
```

Load your own file with `load_keywords_from_path("path/to/keywords.json")`; the bundled one is available through `load_keywords()`.

## Fields

| Field | Type | Meaning |
|---|---|---|
| `word` | string | The term to match. English matching is case-insensitive |
| `alias` | string | Display name, usually the same as `word`. Use it to map spellings onto a canonical name — `Open AI` carries the alias `OpenAI` |
| `score` | integer | Interest weight. See below |
| `language` | `English` \| `Japanese` | Which language the term belongs to. Metadata only — it does not filter matching |
| `category` | string | A free-form category name; see below |

`score` is a signed integer, not a float.

In an external keyword file, `word`, `score`, and `language` are required. `alias` may be omitted and then equals `word`; `category` may be omitted and then becomes `Other`. A category must be a non-empty JSON string after surrounding whitespace is trimmed; values of another JSON type are errors.

Nine names have built-in `Category` variants: `MachineLearning`, `NaturalLanguageProcessing`, `Security`, `Organization`, `ComputerVision`, `Item`, `Topic`, `Task`, and `Other`. Matching those names is exact and case-sensitive. Any other name is preserved as `Category::Custom`, so `"security"` is custom rather than `Security`. Serialising the value writes the same category name back. `KeywordOverride.category` follows the same rules.

## Override files

An override file is also a JSON array, but every field except `word` is optional:

```json
[
  { "word": "Edge AI", "score": 6 },
  { "word": "Old Term", "disabled": true },
  {
    "word": "New Term",
    "score": 5,
    "language": "English",
    "alias": "New Term",
    "category": "Topic"
  }
]
```

Load it with `load_overrides_from_path` or `load_overrides_from_reader`, then pass it with the bundled database to `merge_keywords`. A case-insensitive `word` match updates only the fields present in the override. `disabled: true` removes a matching bundled entry; it does nothing when no entry matches. A new entry requires `score` and `language`, while omitted `alias` and `category` use the same defaults as a full keyword file. Repeated override words use the last record, and new entries follow their first appearance order after the base database.

## The score scale

The score is an *interest weight* for ranking and filtering documents, not a neutral measure of how important a term is in general. Summing the scores of every keyword found in a text separates signal from noise, which is why negative scores exist. In the bundled database scores run from -30 to 10.

| Score | Meaning | Examples from the bundled database |
|---|---|---|
| `10` | Core subject matter, and current-generation frontier models | `Anomaly Detection`, `Prompt Injection`, `Agent Skills`, `GPT-6.2 Astra` |
| `5`–`8` | Strongly related terms, security operations, notable tools, the previous model generation | `Zero Trust`, `vLLM`, `EDR`, `Claude Opus 5` (8) |
| `6` | General NLP and ML tasks — kept, but not core | `Named Entity Recognition`, `Machine Translation`, `Transfer Learning` |
| `5` | Computer vision, XR, media generation, historical malware | `Object Detection`, `Virtual Reality`, `ILOVEYOU` |
| `1`–`4` | Peripheral terms, companies, hardware, models two or more generations old | `Microsoft`, `TSMC`, `CVE`, `GPT-4` (3) |
| `0` | Neutral, or too generic to weight | `Benchmark`, `Machine Learning`, `Dataset` |
| negative | Noise to suppress: shopping, gadget reviews, games, listicles | `ねとらぼ` (-30), `買いもの` (-16), `3選` (-10), `G-STAR` (-8) |

The bundled scores reflect one particular set of interests — AI security, anomaly detection, multi-agent and social simulation, LLMs, and AI agents. Treat them as a starting point and rescore for your own purpose.

### Ambiguous short forms

A short acronym matched case-insensitively will collide with ordinary words: `APT` matches "apt", `SOAR` matches "soar", "soared", and "soaring". The bundled database keeps such entries at score `1` and puts the weight on the unambiguous long form instead — `Advanced Persistent Threat` at 8, `Security Orchestration` at 10. Follow the same pattern when adding your own.

## What the bundled database contains

2,134 entries: 1,557 English and 577 Japanese.

All bundled entries use built-in categories; none are `Custom`.

| Category | Entries |
|---|---|
| `Topic` | 552 |
| `NaturalLanguageProcessing` | 477 |
| `MachineLearning` | 453 |
| `Security` | 316 |
| `Organization` | 158 |
| `Item` | 123 |
| `ComputerVision` | 43 |
| `Other` | 12 |

## Ordering

Entries are sorted by `word`, case-insensitively, in one list that mixes both languages. Kana fall in 五十音 order and kanji in Unicode code point order, which for these scripts is the same thing as sorting by code point throughout. Nothing in the code depends on the order — it exists to keep the file reviewable.

To find a kanji's code point:

```bash
printf '%04X\n' "'漢"
```

## Avoiding double counting

Two entries that match the same text both get reported, and their scores both count. This is easy to do accidentally:

- **The same word twice.** Two records with identical `word` values are matched independently.
- **Spelling variants.** A space or hyphen in a `word` becomes an optional separator, so `Cyber Attack` already matches "CyberAttack" and "Cyber-Attack". A separate `CyberAttack` entry adds nothing but a second hit.
- **Case variants.** English matching is case-insensitive, so `Synthetic Data` and `synthetic data` are the same pattern.
- **One term inside another.** `OWASP` matches inside "OWASP Top 10". This one is often intentional; just be aware the scores add.

The bundled database has no duplicates of the first three kinds.
