[English](library.md) | **日本語**

# ライブラリ API

すべて `keywords` というライブラリ名の下にあり，モジュールは 2 つです．キーワード抽出の `keywords::rsc` と，日本語分かち書きの `keywords::mecab` です．

## `keywords::rsc`

### キーワードの読み込み

```rust
use keywords::rsc::{load_keywords, load_keywords_from_rsc};

// crate に同梱されたデータベース．
let keywords = load_keywords();

// 同じ JSON 形式の独自ファイル．
let keywords = load_keywords_from_rsc("path/to/keywords.json");
```

`load_keywords()` はコンパイル時に埋め込まれた JSON を復元するため，実行時にファイルを必要としません．`load_keywords_from_rsc()` は指定されたパスを読みます．どちらも JSON を解析できなければ panic します．

アプリケーションから外部データベースを使う場合は，panic しない読み込み関数を利用できます．

```rust
use keywords::rsc::{try_load_keywords_from_path, KeywordsError};

fn main() -> Result<(), KeywordsError> {
    let keywords = try_load_keywords_from_path("path/to/keywords.json")?;
    Ok(())
}
```

`load_keywords_from_reader(reader)` は，任意の `std::io::Read` に同じ検証を行います．どちらも失敗時は `KeywordsError::Io` または `KeywordsError::Json` を返し，パスを使う関数のエラーにはそのパスも含まれます．外部キーワードでは `alias` を省略すると `word`，`category` を省略すると `Other` になります．`word`，`score`，`language` は必須です．

同梱データベースを残しつつ，項目単位で追加・上書き・無効化するには，上書きファイルを読み込んで重ね合わせます．

```rust
use keywords::rsc::{
    load_keywords, merge_keywords, try_load_overrides_from_path, KeywordsError,
};

fn main() -> Result<(), KeywordsError> {
    let overrides = try_load_overrides_from_path("path/to/keyword-overrides.json")?;
    let keywords = merge_keywords(load_keywords(), overrides)?;
    Ok(())
}
```

上書き対象の `word` は大文字小文字を区別せずに照合されます．既存項目では指定されていないフィールドが保たれ，`disabled: true` は一致した項目を除きます．新規項目は同梱項目の後ろに追加されます．`load_overrides_from_reader(reader)` を使えば，別の reader から上書き配列を読み込めます．

利用側のコマンドラインアプリケーションでは，`--keywords <path>` または環境変数を受け取り，指定があれば `try_load_keywords_from_path`，無ければ `load_keywords()` を使う構成にできます．

### キーワードの抽出

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let text = "Large Language Models improved Text Summarization and Machine Translation.";
let found = extract_keywords(text, load_keywords(), Language::English);

for keyword in &found {
    println!("{} ({:?}) score {}", keyword.word, keyword.category, keyword.score);
}
```

`extract_keywords` はパターンが一致したキーワードを，データベース内の順序ですべて返します．重複する項目があると同じ語が複数回報告されます．たとえば `Model Inversion` と `Model Inversion Attack` は同じ語句にどちらも一致するので，「1 概念につき 1 件」と仮定せずスコアを合算して扱ってください．

コンパイル済みの正規表現はパターンごとにプロセス終了までキャッシュされるため，後続の走査では同じキーワードのパターンを再コンパイルしません．

キーワードのリストは **値渡し** である点に注意してください．2 つ目のテキストを走査するには `load_keywords()` を呼び直すか，ベクタを clone します．

```rust
let first = extract_keywords(text_a, load_keywords(), Language::English);
let second = extract_keywords(text_b, load_keywords(), Language::English);
```

`Language` 引数は照合方式を選ぶものであって，データベースを絞り込むものではありません．渡したモードで全項目が試されます．日本語モードでは，生テキスト上の出現を文字種と MeCab トークンの境界で判定したあと，分かち書きした文字列への正規表現照合へ進みます．英語モードは従来どおりです．詳しくは [照合の仕組み](architecture.ja.md) を参照してください．

### 型

```rust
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
}
```

`Keyword` は `Clone`，`Debug`，`PartialEq`，`Serialize`，`Deserialize` を derive しています．各フィールドの説明は [キーワードデータベース](keywords.ja.md) にあります．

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

`add_word_to_user_dic(word)` は，ワークスペースルートからの起動を前提に，相対パス `keyword-tools/mecab/dic/user_dic.csv` へ語を追記します．ファイルが存在すれば現在のディスク内容で重複を判定し，存在しなければ実行中のバイナリに埋め込まれた辞書で判定します．末尾の改行が無ければ補ってから追記し，カンマを含む語も 1 つの CSV フィールドとしてエスケープします．新しい行は既存と同じ形式です．

```text
"word",1000,1000,0,"Custom Noun","word"
```

辞書はコンパイル時に埋め込まれるため，追加内容が分かち書きに反映されるのは次回ビルド以降です．

## エラーと panic

`try_load_*`，`load_*_from_reader`，`merge_keywords` は panic せず，`KeywordsError` を返します．従来の `load_keywords_from_rsc` はファイルまたは JSON のエラーで引き続き panic し，`load_keywords` は埋め込まれた JSON が不正な場合に panic します．

MeCab の準備では，復旧できない初期化エラーに引き続き panic を使います．ダウンロードが失敗した場合は原因となった HTTP ステータスや IO エラーを載せて panic し，同じ内容が `log` クレート経由でも出力されるため，logger を入れておけば stderr を収集していない環境でも原因を追えます．

分かち書き器は遅延初期化される static なので，初期化中の panic はプロセスが終わるまでそれを poison します．後続の呼び出しは再試行できず，poison された旨を報告します．ネットワーク不通・プロキシ・ディスク不足といった根本原因を解消したうえで，プロセスを再起動してください．
