use super::*;

#[test]
fn test_keywords_load() {
    let keywords = load_keywords();
    println!("{}", keywords.len());
    assert!(keywords.len() > 0);
}

#[test]
fn test_keywords_load_with_rsc() {
    let rsc = "rsc/rsc.json";
    let keywords = load_keywords_from_rsc(rsc);
    println!("{}", keywords.len());
    assert!(keywords.len() > 0);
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
    assert!(extracted_keywords.len() > 0);
}

#[test]
fn test_extract_keywords_japanese() {
    let text = "これはTransformerモデルです。";
    let keywords = load_keywords();
    let extracted_keywords = extract_keywords(text, keywords, Language::Japanese);
    println!("{:?}", extracted_keywords);
    assert!(extracted_keywords.len() > 0);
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
    assert!(extracted_kwds.len() > 0);
}
