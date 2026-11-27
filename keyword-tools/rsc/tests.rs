use super::*;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should follow the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "keyword-tools-rsc-test-{}-{timestamp}",
            std::process::id(),
        ));
        std::fs::create_dir(&path).expect("temporary test directory should be created");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn japanese_keyword(word: &str) -> Keyword {
    Keyword {
        word: word.to_string(),
        alias: word.to_string(),
        score: 1,
        language: Language::Japanese,
        category: Category::Other,
    }
}

#[test]
fn test_keywords_load() {
    let keywords = load_keywords();
    println!("{}", keywords.len());
    assert!(!keywords.is_empty());
}

#[test]
fn test_keywords_load_with_rsc() {
    let rsc = "rsc/rsc.json";
    let keywords = load_keywords_from_rsc(rsc);
    println!("{}", keywords.len());
    assert!(!keywords.is_empty());
}

#[test]
fn test_keyword_deserialization_defaults_alias_and_category() {
    let json = r#"[
        {
            "word": "External Term",
            "score": 7,
            "language": "English"
        }
    ]"#;

    let keywords = load_keywords_from_reader(json.as_bytes()).unwrap();

    assert_eq!(
        keywords,
        vec![Keyword {
            word: "External Term".to_string(),
            alias: "External Term".to_string(),
            score: 7,
            language: Language::English,
            category: Category::Other,
        }]
    );
}

#[test]
fn test_keyword_serialization_keeps_all_public_fields() {
    let keyword = Keyword {
        word: "External Term".to_string(),
        alias: "external".to_string(),
        score: 7,
        language: Language::English,
        category: Category::Security,
    };

    let value = serde_json::to_value(keyword).unwrap();

    assert_eq!(value["word"], "External Term");
    assert_eq!(value["alias"], "external");
    assert_eq!(value["score"], 7);
    assert_eq!(value["language"], "English");
    assert_eq!(value["category"], "Security");
}

#[test]
fn test_unknown_category_preserves_serde_cause() {
    let json = r#"[
        {
            "word": "External Term",
            "score": 7,
            "language": "English",
            "category": "NotACategory"
        }
    ]"#;

    let error = load_keywords_from_reader(json.as_bytes()).unwrap_err();

    assert!(matches!(error, KeywordsError::Json { .. }));
    assert!(error.to_string().contains("unknown variant `NotACategory`"));
}

#[test]
fn test_wrong_field_type_preserves_serde_cause() {
    let json = r#"[
        {
            "word": "External Term",
            "score": "high",
            "language": "English"
        }
    ]"#;

    let error = load_keywords_from_reader(json.as_bytes()).unwrap_err();

    assert!(matches!(error, KeywordsError::Json { .. }));
    assert!(error.to_string().contains("invalid type"));
}

#[test]
fn test_present_null_alias_is_a_type_error() {
    let json = r#"[
        {
            "word": "External Term",
            "alias": null,
            "score": 7,
            "language": "English"
        }
    ]"#;

    let error = load_keywords_from_reader(json.as_bytes()).unwrap_err();

    assert!(matches!(error, KeywordsError::Json { .. }));
    assert!(error.to_string().contains("invalid type"));
}

#[test]
fn test_path_loaders_include_path_in_errors() {
    let directory = TestDirectory::new();
    let broken_path = directory.path().join("broken.json");
    std::fs::write(&broken_path, b"[{").unwrap();

    let json_error = try_load_keywords_from_path(&broken_path).unwrap_err();
    assert!(matches!(json_error, KeywordsError::Json { .. }));
    assert!(json_error
        .to_string()
        .contains(broken_path.to_string_lossy().as_ref()));

    let missing_path = directory.path().join("missing.json");
    let io_error = try_load_keywords_from_path(&missing_path).unwrap_err();
    assert!(matches!(io_error, KeywordsError::Io { .. }));
    assert!(io_error
        .to_string()
        .contains(missing_path.to_string_lossy().as_ref()));
}

#[test]
fn test_override_path_loader_distinguishes_json_and_io_errors() {
    let directory = TestDirectory::new();
    let broken_path = directory.path().join("broken-overrides.json");
    std::fs::write(&broken_path, b"not json").unwrap();

    let json_error = try_load_overrides_from_path(&broken_path).unwrap_err();
    assert!(matches!(json_error, KeywordsError::Json { .. }));
    assert!(json_error
        .to_string()
        .contains(broken_path.to_string_lossy().as_ref()));

    let missing_path = directory.path().join("missing-overrides.json");
    let io_error = try_load_overrides_from_path(&missing_path).unwrap_err();
    assert!(matches!(io_error, KeywordsError::Io { .. }));
    assert!(io_error
        .to_string()
        .contains(missing_path.to_string_lossy().as_ref()));
}

#[test]
fn test_bundled_keywords_match_reader_loading() {
    assert_eq!(
        load_keywords(),
        load_keywords_from_reader(SRC_JSON).unwrap()
    );
}

fn english_keyword(word: &str, alias: &str, score: isize, category: Category) -> Keyword {
    Keyword {
        word: word.to_string(),
        alias: alias.to_string(),
        score,
        language: Language::English,
        category,
    }
}

fn keyword_override(word: &str) -> KeywordOverride {
    KeywordOverride {
        word: word.to_string(),
        score: None,
        alias: None,
        language: None,
        category: None,
        disabled: false,
    }
}

#[test]
fn test_merge_overwrites_only_specified_fields_case_insensitively() {
    let base = english_keyword("Existing Term", "existing", 3, Category::Security);
    let mut replacement = keyword_override("EXISTING TERM");
    replacement.score = Some(9);

    let merged = merge_keywords(vec![base.clone()], vec![replacement]).unwrap();

    assert_eq!(merged, vec![Keyword { score: 9, ..base }]);
}

#[test]
fn test_merge_disables_existing_and_ignores_missing_disabled_keyword() {
    let kept = english_keyword("Kept Term", "kept", 2, Category::Topic);
    let removed = english_keyword("Removed Term", "removed", 3, Category::Security);
    let mut disable_existing = keyword_override("removed term");
    disable_existing.disabled = true;
    let mut disable_missing = keyword_override("Never Added");
    disable_missing.disabled = true;

    let merged = merge_keywords(
        vec![kept.clone(), removed],
        vec![disable_existing, disable_missing],
    )
    .unwrap();

    assert_eq!(merged, vec![kept]);
}

#[test]
fn test_merge_appends_new_keywords_in_override_order_with_defaults() {
    let base = english_keyword("Base Term", "base", 1, Category::Topic);
    let mut first = keyword_override("First New");
    first.score = Some(4);
    first.language = Some(Language::English);
    let mut second = keyword_override("Second New");
    second.score = Some(5);
    second.language = Some(Language::Japanese);
    second.alias = Some("second".to_string());
    second.category = Some(Category::Task);

    let merged = merge_keywords(vec![base.clone()], vec![first, second]).unwrap();

    assert_eq!(
        merged,
        vec![
            base,
            Keyword {
                word: "First New".to_string(),
                alias: "First New".to_string(),
                score: 4,
                language: Language::English,
                category: Category::Other,
            },
            Keyword {
                word: "Second New".to_string(),
                alias: "second".to_string(),
                score: 5,
                language: Language::Japanese,
                category: Category::Task,
            },
        ]
    );
}

#[test]
fn test_merge_requires_score_and_language_for_new_keywords() {
    let mut missing_score = keyword_override("Missing Score");
    missing_score.language = Some(Language::English);
    let score_error = merge_keywords(Vec::new(), vec![missing_score]).unwrap_err();
    assert!(matches!(score_error, KeywordsError::Merge { .. }));
    assert!(score_error.to_string().contains("Missing Score"));
    assert!(score_error.to_string().contains("score"));

    let mut missing_language = keyword_override("Missing Language");
    missing_language.score = Some(1);
    let language_error = merge_keywords(Vec::new(), vec![missing_language]).unwrap_err();
    assert!(matches!(language_error, KeywordsError::Merge { .. }));
    assert!(language_error.to_string().contains("Missing Language"));
    assert!(language_error.to_string().contains("language"));
}

#[test]
fn test_merge_uses_last_duplicate_override_without_changing_order() {
    let base = english_keyword("Base", "base", 1, Category::Topic);
    let mut first = keyword_override("Repeated New");
    first.score = Some(2);
    first.language = Some(Language::English);
    first.alias = Some("old alias".to_string());
    let mut middle = keyword_override("Middle New");
    middle.score = Some(3);
    middle.language = Some(Language::English);
    let mut last = keyword_override("REPEATED NEW");
    last.score = Some(4);
    last.language = Some(Language::Japanese);

    let merged = merge_keywords(vec![base.clone()], vec![first, middle, last]).unwrap();

    assert_eq!(merged[0], base);
    assert_eq!(merged[1].word, "REPEATED NEW");
    assert_eq!(merged[1].alias, "REPEATED NEW");
    assert_eq!(merged[1].score, 4);
    assert_eq!(merged[1].language, Language::Japanese);
    assert_eq!(merged[2].word, "Middle New");
}

#[test]
fn test_override_reader_and_merged_keywords_work_with_extraction() {
    let json = r#"[
        {"word": "Disabled Term", "disabled": true},
        {"word": "Added Term", "score": 8, "language": "English"}
    ]"#;
    let overrides = load_overrides_from_reader(json.as_bytes()).unwrap();
    let base = vec![english_keyword(
        "Disabled Term",
        "disabled",
        2,
        Category::Topic,
    )];
    let merged = merge_keywords(base, overrides).unwrap();

    let extracted = extract_keywords(
        "Disabled Term and Added Term are mentioned.",
        merged,
        Language::English,
    );

    assert_eq!(extracted.len(), 1);
    assert_eq!(extracted[0].word, "Added Term");
}

#[test]
fn test_keyword_get_keyword_ptn() {
    let keyword = Keyword {
        word: "Transformer".to_string(),
        alias: "ML".to_string(),
        score: 10,
        language: Language::English,
        category: Category::MachineLearning,
    };
    let re_str = keyword.get_keyword_ptn();
    let re = Regex::new(&re_str).unwrap();
    assert!(re.is_match("Transformer"));
    assert!(re.is_match("transformer"));
    assert!(re.is_match("transformers"));
    assert!(re.is_match("transformer-like"));
    assert!(re.is_match("super-transformer"));
    assert!(re.is_match("transformer's"));
    assert!(re.is_match("transformer."));
    assert!(re.is_match("transformer,"));
    assert!(re.is_match("transformer:"));
    assert!(re.is_match("transformer;"));
    assert!(re.is_match("transformer)"));
    assert!(re.is_match("transformer'"));
    assert!(re.is_match("transformer\""));
    assert!(re.is_match("transformer("));
    assert!(re.is_match("this is a transformer."));
}

#[test]
fn test_keyword_ptn_escapes_metacharacters() {
    let keyword = Keyword {
        word: "GPT-5.4".to_string(),
        alias: "GPT-5.4".to_string(),
        score: 10,
        language: Language::English,
        category: Category::MachineLearning,
    };
    let re = Regex::new(&keyword.get_keyword_ptn()).unwrap();
    assert!(re.is_match("we tested GPT-5.4 here"));
    // the `.` must be literal, not a wildcard
    assert!(!re.is_match("we tested GPT-5x4 here"));
    assert!(!re.is_match("we tested GPT-5,4 here"));

    // separators stay flexible: `-` and ` ` both collapse to an optional separator
    let keyword = Keyword {
        word: "Cyber Attack".to_string(),
        alias: "Cyber Attack".to_string(),
        score: 1,
        language: Language::English,
        category: Category::Security,
    };
    let re = Regex::new(&keyword.get_keyword_ptn()).unwrap();
    assert!(re.is_match("a CyberAttack happened"));
    assert!(re.is_match("a Cyber-Attack happened"));
    assert!(re.is_match("a Cyber Attack happened"));
}

#[test]
fn test_extract_keywords_english() {
    let text = "This is a Transformer model.";
    let keywords = load_keywords();
    let extracted_keywords = extract_keywords(text, keywords, Language::English);
    println!("{:?}", extracted_keywords);
    assert!(!extracted_keywords.is_empty());
}

#[test]
fn test_extract_keywords_japanese() {
    let text = "これはTransformerモデルです。";
    let keywords = load_keywords();
    let extracted_keywords = extract_keywords(text, keywords, Language::Japanese);
    println!("{:?}", extracted_keywords);
    assert!(!extracted_keywords.is_empty());
}

#[test]
fn test_japanese_matching_rejects_substrings_without_valid_boundaries() {
    let cases = [
        ("理研", "管理研究の手法を比較した。"),
        ("AI", "サーバーでRAIDを構成した。"),
        ("AR", "ARMベースのサーバー"),
        ("CAV", "CAVEという洞窟探索ゲーム"),
        ("レビュー", "720p のプレビュー"),
        ("グラフ", "美麗な3Dグラフィックス"),
        ("メタ", "メタリックブルー"),
        ("ポイント", "チェックポイントの重み"),
        ("3選", "★3選手は初期状態"),
    ];

    for (word, text) in cases {
        let extracted = extract_keywords(text, vec![japanese_keyword(word)], Language::Japanese);
        assert!(extracted.is_empty(), "{word:?} must not match {text:?}");
    }
}

#[test]
fn test_japanese_matching_accepts_script_and_token_boundaries() {
    let cases = [
        (vec!["富士通"], "富士通研究所が発表した。"),
        (vec!["理研"], "理研が新しいスパコンを公開。"),
        (vec!["AI", "エッジ AI"], "エッジAIの導入事例。"),
        (vec!["画像生成"], "画像生成AIに作りたい画像"),
        (
            vec!["サイバーセキュリティ"],
            "両社はサイバーセキュリティー領域で連携",
        ),
        (vec!["CVSS"], "「CVSSv3.1」のベーススコア"),
        (vec!["LLM"], "LLMsを使った"),
        (vec!["AWS"], "AWSのサービス"),
    ];

    for (words, text) in cases {
        let keywords = words
            .iter()
            .map(|word| japanese_keyword(word))
            .collect::<Vec<_>>();
        let extracted = extract_keywords(text, keywords.clone(), Language::Japanese);
        assert_eq!(extracted, keywords, "unexpected matches for {text:?}");
    }
}

#[test]
fn test_joined_token_text_rejoins_adjacent_ascii_fragments() {
    let tokens = vec![("AR".to_string(), 0..2), ("M".to_string(), 2..3)];

    assert_eq!(joined_token_text("ARM", &tokens), "ARM");
}

#[test]
fn test_joined_token_text_keeps_a_space_for_a_source_gap() {
    let tokens = vec![("AR".to_string(), 0..2), ("M".to_string(), 3..4)];

    assert_eq!(joined_token_text("AR M", &tokens), "AR M");
}

#[test]
fn test_japanese_matching_accepts_any_boundary_valid_occurrence() {
    let keyword = japanese_keyword("AI");

    let extracted = extract_keywords(
        "RAIDを構成し，AIを導入した。",
        vec![keyword.clone()],
        Language::Japanese,
    );

    assert_eq!(extracted, vec![keyword]);
}

#[test]
fn test_compiled_regex_is_reused() {
    let keyword = Keyword {
        word: "Cache Probe 87421".to_string(),
        alias: "cache-probe".to_string(),
        score: 1,
        language: Language::English,
        category: Category::Other,
    };
    let pattern = keyword.get_keyword_ptn();

    let first = compiled_regex(&pattern);
    let second = compiled_regex(&pattern);

    assert!(std::sync::Arc::ptr_eq(&first, &second));
}

#[test]
fn test_invalid_regex_panic_does_not_poison_the_cache() {
    let panic = std::panic::catch_unwind(|| compiled_regex("("));
    assert!(panic.is_err());

    assert!(compiled_regex("^still-usable$").is_match("still-usable"));
}

#[test]
fn test_japanese_substring_match_does_not_compile_regex() {
    let keyword = Keyword {
        word: "直接一致キャッシュ確認語".to_string(),
        alias: "cache-probe-ja".to_string(),
        score: 1,
        language: Language::Japanese,
        category: Category::Other,
    };
    let pattern = keyword.get_keyword_ptn();
    REGEX_CACHE.lock().unwrap().remove(&pattern);

    let extracted = extract_keywords(
        "これは直接一致キャッシュ確認語を含みます。",
        vec![keyword.clone()],
        Language::Japanese,
    );

    assert_eq!(extracted, vec![keyword]);
    assert!(!REGEX_CACHE.lock().unwrap().contains_key(&pattern));
}

#[test]
fn test_each_keywords() {
    let kws = load_keywords();
    for kw in kws.into_iter() {
        let surface = kw.word.clone();
        let text_en = format!("This is {} .", surface);
        let text_ja = format!("これは{}です。", surface);
        let extracted_keywords_en = extract_keywords(&text_en, vec![kw.clone()], Language::English);
        let extracted_keywords_ja =
            extract_keywords(&text_ja, vec![kw.clone()], Language::Japanese);

        if !extracted_keywords_en.contains(&kw) {
            println!(
                "WARNING!(EN): {:?} (extracted: {:?})",
                kw, extracted_keywords_en
            );
        }
        if !extracted_keywords_ja.contains(&kw) {
            println!(
                "WARNING!(JA): {:?} (extracted: {:?})",
                kw, extracted_keywords_ja
            );
        }
    }
}

#[test]
fn test_sample_text() {
    let keywords = load_keywords();
    let text = "After the introduction of Large Language Models (LLMs), there have been substantial improvements in the performance of Natural Language Generation (NLG) tasks, including Text Summarization and Machine Translation.";

    let extracted_kwds = extract_keywords(text, keywords, Language::English);

    println!("{:?}", extracted_kwds);
    assert!(!extracted_kwds.is_empty());
}
