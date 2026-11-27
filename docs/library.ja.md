[English](library.md) | **日本語**

# ライブラリ API

すべて `keywords` というライブラリ名の下にあり，モジュールは 2 つです．キーワード抽出の `keywords::rsc` と，日本語分かち書きの `keywords::mecab` です．

## `keywords::rsc`

### キーワードの読み込み

```rust
use keywords::rsc::{load_keywords, load_keywords_from_path, KeywordsError};

// crate に同梱されたデータベース．
let keywords = load_keywords();

// 同じ JSON 形式の独自ファイル．
fn main() -> Result<(), KeywordsError> {
    let keywords = load_keywords_from_path("path/to/keywords.json")?;
    Ok(())
}
```

`load_keywords()` はコンパイル時に埋め込まれた JSON を復元するため，実行時にファイルを必要としません．`load_keywords_from_path(path)` と `load_keywords_from_reader(reader)` は panic せず，失敗時に `KeywordsError::Io` または `KeywordsError::Json` を返します．パスを使う関数のエラーにはそのパスも含まれます．外部キーワードでは `alias` を省略すると `word`，`category` を省略すると `Other` になります．`word`，`score`，`language` は必須です．明示的な `null` は省略とは異なり，これらのフィールドでは従来どおりエラーです．

同梱データベースを残しつつ，項目単位で追加・上書き・無効化するには，上書きファイルを読み込んで重ね合わせます．

```rust
use keywords::rsc::{
    load_keywords, load_overrides_from_path, merge_keywords, KeywordsError,
};

fn main() -> Result<(), KeywordsError> {
    let overrides = load_overrides_from_path("path/to/keyword-overrides.json")?;
    let keywords = merge_keywords(load_keywords(), overrides)?;
    Ok(())
}
```

上書き対象の `word` は大文字小文字を区別せずに照合されます．既存項目では指定されていないフィールドが保たれ，`disabled: true` は一致した項目を除きます．新規項目は同梱項目の後ろに追加されます．`load_overrides_from_reader(reader)` を使えば，別の reader から上書き配列を読み込めます．

利用側のコマンドラインアプリケーションでは，`--keywords <path>` または環境変数を受け取り，指定があれば `load_keywords_from_path`，無ければ `load_keywords()` を使う構成にできます．

### キーワードの抽出

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let text = "Large Language Models improved Text Summarization and Machine Translation.";
let keywords = load_keywords();
let found = extract_keywords(text, &keywords, Language::English);

for keyword in &found {
    println!("{} ({:?}) score {}", keyword.word, keyword.category, keyword.score);
}
```

`extract_keywords` はパターンが一致したキーワードを，データベース内の順序ですべて返します．重複する項目があると同じ語が複数回報告されます．たとえば `Model Inversion` と `Model Inversion Attack` は同じ語句にどちらも一致するので，「1 概念につき 1 件」と仮定せずスコアを合算して扱ってください．

コンパイル済みの正規表現はパターンごとにプロセス終了までキャッシュされるため，後続の走査では同じキーワードのパターンを再コンパイルしません．

キーワードのリストはスライスとして借用されます．同じデータベースで複数のテキストを走査でき，一致した `Keyword` は各結果へ clone されます．

```rust
let keywords = load_keywords();
let first = extract_keywords(text_a, &keywords, Language::English);
let second = extract_keywords(text_b, &keywords, Language::English);
```

`Language` 引数は照合方式を選ぶものであって，データベースを絞り込むものではありません．渡したモードで全項目が試されます．日本語モードでは，生テキスト上の出現を文字種と MeCab トークンの境界で判定したあと，分かち書きした文字列への正規表現照合へ進みます．英語モードは従来どおりです．詳しくは [照合の仕組み](architecture.ja.md) を参照してください．

### 型

```rust
#[non_exhaustive]
pub struct Keyword {
    pub word: String,
    pub alias: String,
    pub score: isize,
    pub language: Language,
    pub category: Category,
}

pub enum Language {
    English,
    Japanese,
}

#[non_exhaustive]
pub enum Category {
    MachineLearning,
    NaturalLanguageProcessing,
    Security,
    Organization,
    ComputerVision,
    Item,
    Topic,
    Task,
    Other,
    Custom(String),
}
```

`Keyword` と `Category` は non-exhaustive です．キーワードは `Keyword::new(word, score, language)` で作ります．`alias` は `word`，`category` は `Other` になり，`with_alias` と `with_category` で変更できます．

```rust
use keywords::rsc::{Category, Keyword, Language};

let keyword = Keyword::new("Prompt Injection", 10, Language::English)
    .with_alias("Prompt injection")
    .with_category(Category::Security);
```

組み込みカテゴリ名は上の `Custom` を除く 9 種類です．それ以外の空でない文字列は `Category::Custom` になります．周囲の空白を除いたあと，名前を大文字小文字まで完全一致で判定します．空文字列は JSON ではエラーとなり，`From`／`FromStr` では `Other` になります．`as_str()` と `Display` は保持している名前を返します．等価性とハッシュも名前を基準にするため，`Category::Custom("Security".into())` と `Category::Security` は等しく，ハッシュ集合でも同じ要素になります．列挙が non-exhaustive なので，利用側の `match` にはワイルドカードの arm が必要です．

`KeywordOverride` も non-exhaustive です．`KeywordOverride::new(word)` と，`with_score`，`with_alias`，`with_language`，`with_category`，`disabled` の builder で作ります．

`Language` は `Copy`，`Eq`，`Hash` を実装します．各フィールドの説明は [キーワードデータベース](keywords.ja.md) にあります．

`Keyword::get_keyword_ptn()` はその項目のために組み立てられた正規表現を返します．なぜ一致した（しなかった）のかを調べるときに役立ちます．

## `keywords::mecab`

### 日本語の分かち書き

```rust
use keywords::mecab::mecab_tokenize;

for token in mecab_tokenize("東京都に住んでいます") {
    println!("{} / {} / {}", token.surface, token.pos1, token.pos2);
}
```

```text
東京 / 名詞 / 固有名詞
都 / 名詞 / 普通名詞
に / 助詞 / 格助詞
```

```rust
pub struct MeCabToken {
    pub surface: String,
    pub pos1: String,
    pub pos2: String,
    pub feature: String,
}
```

`surface` は出現したままの表記，`pos1` と `pos2` は品詞タグの第 1・第 2 階層，`feature` は MeCab の素性文字列の 3 番目のフィールドです．

最初の呼び出しで分かち書き器が初期化され，辞書が `~/.mecab/dic/` にキャッシュされていなければダウンロードと展開が走ります．Windows では保存先が `%USERPROFILE%\.mecab\dic\` になります．以降の呼び出しは再利用します．各呼び出しは文の設定から全トークンの収集まで mutex を保持するため，並行呼び出しはテキストを混在させずに直列化されます．

### ユーザ辞書

MeCab が機械学習・セキュリティ用語を分割してしまわないよう，1,000 語を超えるユーザ辞書を crate に埋め込んでいます．

リポジトリのユーザ辞書へ語を加える場合は，`keyword-tools/mecab/dic/user_dic.csv` を直接編集します．ヘッダなしの既存 CSV 形式を保ってください．

```text
"word",1000,1000,0,"Custom Noun","word"
```

必要に応じて CSV フィールドをエスケープし，重複行を避けてください．辞書はコンパイル時に埋め込まれるため，追加内容が分かち書きに反映されるのは次回ビルド以降です．

## エラーと panic

パスからの読み込み関数，`load_*_from_reader`，`merge_keywords` は panic せず，`KeywordsError` を返します．`load_keywords` が panic するのは，crate に埋め込まれた JSON が不正な場合だけです．

MeCab の準備では，復旧できない初期化エラーに引き続き panic を使います．ダウンロードが失敗した場合は原因となった HTTP ステータスや IO エラーを載せて panic し，同じ内容が `log` クレート経由でも出力されるため，logger を入れておけば stderr を収集していない環境でも原因を追えます．

分かち書き器は遅延初期化される static なので，初期化中の panic はプロセスが終わるまでそれを poison します．後続の呼び出しは再試行できず，poison された旨を報告します．ネットワーク不通・プロキシ・ディスク不足といった根本原因を解消したうえで，プロセスを再起動してください．
