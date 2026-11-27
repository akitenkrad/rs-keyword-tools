[English](migration-2.0.md) | **日本語**

# 2.0 への移行

2.0 ではカテゴリを拡張可能にし，`Keyword` に安定した構築 API を設け，抽出時にキーワード一覧を借用するようにしました．重複していた読み込み関数と辞書保守関数も削除しています．

## 自由形式のカテゴリ

`Category` は non-exhaustive になり，`Custom(String)` が加わりました．組み込み名は従来と同じ 9 種類で，`MachineLearning`，`NaturalLanguageProcessing`，`Security`，`Organization`，`ComputerVision`，`Item`，`Topic`，`Task`，`Other` です．

JSON のカテゴリ名は周囲の空白を除いたあと，組み込み名と大文字小文字まで完全一致で比較されます．それ以外の空でない名前は `Custom` になり，シリアライズ時に同じ名前へ戻ります．したがって `"Security"` は組み込み variant，`"security"` は `Custom("security")` です．空白除去後に空ならデシリアライズエラーです．一方，`Category::from` と `FromStr` は空文字列を `Other` にします．

列挙が non-exhaustive になったため，利用側の `match` にはワイルドカードの arm を加えます．

変更前:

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

変更後:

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

カテゴリ名が必要な場合は `as_str()` または `Display` を使います．等価性とハッシュも `as_str()` に基づくため，組み込み名と同じ文字列を持つ独自値は，組み込み variant と等しく，同じハッシュになります．

```rust
assert_eq!(Category::Custom("Security".into()), Category::Security);
```

直接構築するとこの状態を作れますが，`"Security"` を parse した結果は組み込み variant です．`KeywordOverride.category` にも `Keyword.category` と同じ解析規則を適用します．

## `Keyword` の構築

`Keyword` は non-exhaustive になりました．フィールドは読み取り用に引き続き公開されていますが，crate の外から構造体リテラルは使えません．`Keyword::new` で作り，必要な builder を続けます．コンストラクタは `alias` を `word`，`category` を `Other` にします．

変更前:

```rust
let keyword = Keyword {
    word: "Prompt Injection".to_string(),
    alias: "Prompt injection".to_string(),
    score: 10,
    language: Language::English,
    category: Category::Security,
};
```

変更後:

```rust
let keyword = Keyword::new("Prompt Injection", 10, Language::English)
    .with_alias("Prompt injection")
    .with_category(Category::Security);
```

既定値のままでよい builder は省略できます．`with_category` は文字列も受け取るため，`.with_category("ResearchArea")` で独自カテゴリを作れます．JSON の既定値と明示的な `null` の扱いは 1.1 から変わりません．`Language` は新たに `Copy`，`Eq`，`Hash` を実装します．

`KeywordOverride` も同じ理由で non-exhaustive になりました．`KeywordOverride::new(word)` で作り（それだけでは何も変更しません），`with_score`，`with_alias`，`with_language`，`with_category`，`disabled` の builder で指定します．

```rust
let addition = KeywordOverride::new("New Term")
    .with_score(5)
    .with_language(Language::English);
let removal = KeywordOverride::new("Old Term").disabled();
```

上書きファイルには影響しません．コードで上書きを組み立てる場合だけが対象です．

## キーワード一覧の借用

`extract_keywords` は `&[Keyword]` を受け取るようになりました．照合結果と順序は変わらず，返すベクタには一致したキーワードの clone が入ります．同じ入力スライスを何度でも走査に使えます．

変更前:

```rust
let found = extract_keywords(text, kws.clone(), lang);
```

変更後:

```rust
let found = extract_keywords(text, &kws, lang);
let found_again = extract_keywords(other_text, &kws, lang);
```

## 関数名の変更と API の削除

パスからの読み込みは引き続き fallible ですが，`try_` 接頭辞を外しました．

変更前:

```rust
let keywords = try_load_keywords_from_path("keywords.json")?;
let overrides = try_load_overrides_from_path("overrides.json")?;
```

変更後:

```rust
let keywords = load_keywords_from_path("keywords.json")?;
let overrides = load_overrides_from_path("overrides.json")?;
```

旧名の alias はありません．`load_keywords_from_reader` と `load_overrides_from_reader` の名前は変わりません．

panic する `load_keywords_from_rsc` は削除されました．fallible なパス読み込みへ置き換え，`KeywordsError` を伝播または処理します．

変更前:

```rust
let keywords = load_keywords_from_rsc("keywords.json");
```

変更後:

```rust
let keywords = load_keywords_from_path("keywords.json")?;
```

`mecab::add_word_to_user_dic` も削除されました．crate のユーザ辞書を保守する場合は `keyword-tools/mecab/dic/user_dic.csv` を直接編集し，ヘッダなしの CSV 形式を保ち，重複行を避けてください．埋め込みデータを更新するには再ビルドが必要です．実行時固有の語が必要なアプリケーションでは独自のキーワード JSON を管理してください．crate のチェックアウトを書き換える代替 API はありません．
