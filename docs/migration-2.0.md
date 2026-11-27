**English** | [日本語](migration-2.0.ja.md)

# Migrating to 2.0

Version 2.0 makes categories extensible, gives `Keyword` a stable construction API, borrows keyword lists during extraction, and removes redundant loading and dictionary-maintenance functions.

## Free-form categories

`Category` is now non-exhaustive and includes `Custom(String)`. The nine built-in names remain `MachineLearning`, `NaturalLanguageProcessing`, `Security`, `Organization`, `ComputerVision`, `Item`, `Topic`, `Task`, and `Other`.

JSON category names are trimmed, then compared exactly and case-sensitively with the built-in names. Any other non-empty name becomes `Custom` and serialises back to the same name. Thus `"Security"` selects the built-in, while `"security"` becomes `Custom("security")`. An empty string after trimming is a deserialisation error. `Category::from` and `FromStr` instead map an empty string to `Other`.

Because the enum is non-exhaustive, add a wildcard arm to downstream matches.

Before:

```rust
let label = match category {
    Category::MachineLearning => "ML",
    Category::NaturalLanguageProcessing => "NLP",
    Category::Security => "Security",
    Category::Organization => "Organization",
    Category::ComputerVision => "CV",
    Category::Item => "Item",
    Category::Topic => "Topic",
    Category::Task => "Task",
    Category::Other => "Other",
};
```

After:

```rust
let label = match category {
    Category::MachineLearning => "ML",
    Category::NaturalLanguageProcessing => "NLP",
    Category::Security => "Security",
    Category::Organization => "Organization",
    Category::ComputerVision => "CV",
    Category::Item => "Item",
    Category::Topic => "Topic",
    Category::Task => "Task",
    Category::Other => "Other",
    _ => category.as_str(),
};
```

Use `as_str()` or `Display` when you need the category name. Equality and hashing also use `as_str()`, so a custom value with a built-in spelling compares as the built-in and has the same hash:

```rust
assert_eq!(Category::Custom("Security".into()), Category::Security);
```

This can arise through direct construction; parsing `"Security"` produces the built-in variant. `KeywordOverride.category` applies the same parsing rules as `Keyword.category`.

## Constructing keywords

`Keyword` is now non-exhaustive. Its fields remain public for reading, but code outside the crate can no longer use a struct literal. Construct it with `Keyword::new`, then apply builders. The constructor sets `alias` to `word` and `category` to `Other`.

Before:

```rust
let keyword = Keyword {
    word: "Prompt Injection".to_string(),
    alias: "Prompt injection".to_string(),
    score: 10,
    language: Language::English,
    category: Category::Security,
};
```

After:

```rust
let keyword = Keyword::new("Prompt Injection", 10, Language::English)
    .with_alias("Prompt injection")
    .with_category(Category::Security);
```

Omit a builder when its default is appropriate. `with_category` also accepts a string, so `.with_category("ResearchArea")` creates a custom category. JSON defaults and explicit-`null` handling are unchanged from 1.1. `Language` now implements `Copy`, `Eq`, and `Hash`.

`KeywordOverride` is non-exhaustive for the same reason. Build it with `KeywordOverride::new(word)`, which changes nothing on its own, and the builders `with_score`, `with_alias`, `with_language`, `with_category`, and `disabled`:

```rust
let addition = KeywordOverride::new("New Term")
    .with_score(5)
    .with_language(Language::English);
let removal = KeywordOverride::new("Old Term").disabled();
```

Override files are unaffected; this only concerns overrides built in code.

## Borrowing keyword lists

`extract_keywords` now takes `&[Keyword]`. Matching and result order are unchanged, and the returned vector still contains clones of the matching keywords. Reuse the same input slice for as many scans as needed.

Before:

```rust
let found = extract_keywords(text, kws.clone(), lang);
```

After:

```rust
let found = extract_keywords(text, &kws, lang);
let found_again = extract_keywords(other_text, &kws, lang);
```

## Renamed and removed APIs

The path loaders remain fallible but no longer use the `try_` prefix.

Before:

```rust
let keywords = try_load_keywords_from_path("keywords.json")?;
let overrides = try_load_overrides_from_path("overrides.json")?;
```

After:

```rust
let keywords = load_keywords_from_path("keywords.json")?;
let overrides = load_overrides_from_path("overrides.json")?;
```

There are no aliases for the old names. `load_keywords_from_reader` and `load_overrides_from_reader` keep their names.

The panicking `load_keywords_from_rsc` was removed. Replace it with the fallible path loader and propagate or handle `KeywordsError`.

Before:

```rust
let keywords = load_keywords_from_rsc("keywords.json");
```

After:

```rust
let keywords = load_keywords_from_path("keywords.json")?;
```

`mecab::add_word_to_user_dic` was also removed. To maintain the crate's user dictionary, edit `keyword-tools/mecab/dic/user_dic.csv` directly, preserve its headerless CSV format, avoid duplicate rows, and rebuild so the embedded data is refreshed. Applications that need runtime-specific terms should maintain their own keyword JSON; there is no replacement API that mutates the crate checkout.
