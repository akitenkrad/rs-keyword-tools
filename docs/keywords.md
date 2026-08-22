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

Load your own file with `load_keywords_from_rsc("path/to/keywords.json")`; the bundled one is available through `load_keywords()`.

## Fields

| Field | Type | Meaning |
|---|---|---|
| `word` | string | The term to match. English matching is case-insensitive |
| `alias` | string | Display name, usually the same as `word`. Use it to map spellings onto a canonical name — `Open AI` carries the alias `OpenAI` |
| `score` | integer | Interest weight. See below |
| `language` | `English` \| `Japanese` | Which language the term belongs to. Metadata only — it does not filter matching |
| `category` | enum | One of `MachineLearning`, `NaturalLanguageProcessing`, `Security`, `Organization`, `ComputerVision`, `Item`, `Topic`, `Task`, `Other` |

`score` is a signed integer, not a float.

## The score scale

The score is an *interest weight* for ranking and filtering documents, not a neutral measure of how important a term is in general. Summing the scores of every keyword found in a text separates signal from noise, which is why negative scores exist. In the bundled database scores run from -30 to 10.

| Score | Meaning | Examples from the bundled database |
|---|---|---|
| `10` | Core subject matter | `Anomaly Detection`, `Prompt Injection`, `Claude Opus 5` |
| `5`–`8` | Strongly related terms, security operations, notable tools | `Zero Trust`, `vLLM`, `EDR`, `Vector Database` |
| `1`–`4` | Peripheral terms, companies, hardware | `Microsoft`, `TSMC`, `Chiplet`, `CVE` |
| `0` | Neutral, or too generic to weight | `Benchmark`, `Machine Learning`, `Dataset` |
| negative | Noise to suppress: shopping, gadget reviews, listicles | `ねとらぼ` (-30), `買いもの` (-16), `3選` (-10), `発売` (-8) |

The bundled scores reflect one particular set of interests — AI security, anomaly detection, multi-agent simulation, NLP, and AI agents. Treat them as a starting point and rescore for your own purpose.

### Ambiguous short forms

A short acronym matched case-insensitively will collide with ordinary words: `APT` matches "apt", `SOAR` matches "soar", "soared", and "soaring". The bundled database keeps such entries at score `1` and puts the weight on the unambiguous long form instead — `Advanced Persistent Threat` at 8, `Security Orchestration` at 10. Follow the same pattern when adding your own.

## What the bundled database contains

1,864 entries: 1,324 English and 540 Japanese.

| Category | Entries |
|---|---|
| `Topic` | 483 |
| `NaturalLanguageProcessing` | 445 |
| `MachineLearning` | 430 |
| `Security` | 238 |
| `Organization` | 136 |
| `Item` | 89 |
| `ComputerVision` | 43 |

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
