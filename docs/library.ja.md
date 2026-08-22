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

キーワードのリストは **値渡し** である点に注意してください．2 つ目のテキストを走査するには `load_keywords()` を呼び直すか，ベクタを clone します．

```rust
let first = extract_keywords(text_a, load_keywords(), Language::English);
let second = extract_keywords(text_b, load_keywords(), Language::English);
```

`Language` 引数は照合方式を選ぶものであって，データベースを絞り込むものではありません．渡したモードで全項目が試されます．[照合の仕組み](architecture.ja.md) を参照してください．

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

最初の呼び出しで分かち書き器が初期化され，辞書がキャッシュされていなければダウンロードと展開が走ります．以降の呼び出しは再利用します．分かち書き器は mutex の内側にあるため，並行呼び出しは直列化されます．

### ユーザ辞書

MeCab が機械学習・セキュリティ用語を分割してしまわないよう，1,000 語を超えるユーザ辞書を crate に埋め込んでいます．

`add_word_to_user_dic(word)` はその CSV に語を追記します．書き込み先が相対パス `src/mecab/dic/user_dic.csv` なので，そのような配置のチェックアウトからプロセスを起動したときにしか意味を持たず，さらに辞書はコンパイル時に埋め込まれるため反映は次回ビルド以降になります．自分のビルドに語を足すなら `keyword-tools/mecab/dic/user_dic.csv` を直接編集してください．

```text
word,1000,1000,0,カスタム名詞,reading
```

## エラーと panic

公開関数は `Result` を返さず panic します．ダウンロードが失敗した場合は原因となった HTTP ステータスや IO エラーを載せて panic し，同じ内容が `log` クレート経由でも出力されるため，logger を入れておけば stderr を収集していない環境でも原因を追えます．

分かち書き器は遅延初期化される static なので，初期化中の panic はプロセスが終わるまでそれを poison します．後続の呼び出しは再試行できず，poison された旨を報告します．ネットワーク不通・プロキシ・ディスク不足といった根本原因を解消したうえで，プロセスを再起動してください．
