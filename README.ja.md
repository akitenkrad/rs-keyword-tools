<p align="center"><img src="docs/assets/hero.svg" width="100%"></p>

[English](README.md) | **日本語**

# keyword-tools

テキストを走査してキーワードを取り出し，それぞれにスコアを付けて返します．英語はパターンで照合し，日本語は MeCab で分かち書きしてから照合するので，単純な部分文字列一致ではなく語の切れ目を踏まえて拾えます．機械学習・自然言語処理・コンピュータビジョン・セキュリティとその周辺組織をカバーする 2,134 語のキーワードデータベースを同梱していますが，独自のものに差し替えることもできます．

## インストール

```bash
cargo add keyword-tools
```

Rust 1.88 以降が必要です．crate 名は `keyword-tools`，公開されるライブラリ名は `keywords` です．

初回の日本語分かち書き時に MeCab 辞書（約 66 MB）を `~/.mecab/dic/` へダウンロードしてキャッシュするため，その呼び出しだけはネットワークを必要とします．Windows では保存先が `%USERPROFILE%\.mecab\dic\` になります．

## クイックスタート

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let keywords = load_keywords();
let text = "Large Language Models improved Text Summarization and Machine Translation.";

let found = extract_keywords(text, &keywords, Language::English);
let total: isize = found.iter().map(|k| k.score).sum();

println!("{} keywords, total score {}", found.len(), total);
```

日本語も同じ形で，`Language::Japanese` を渡します．

```rust
use keywords::rsc::{extract_keywords, load_keywords, Language};

let text = "生成AIの活用が進む一方、プロンプトインジェクションへの対策が課題となっている。";
let keywords = load_keywords();
let found = extract_keywords(text, &keywords, Language::Japanese);
```

## 独自のキーワード

同梱のデータベースは，同じ形式のファイルで丸ごと差し替えるか，追加・スコア変更・無効化だけを書いた小さなファイルを上に重ねられます．`category` と `alias` は省略できます．

```rust
use keywords::rsc::{load_keywords, load_overrides_from_path, merge_keywords};

let overrides = load_overrides_from_path("my-keywords.json")?;
let keywords = merge_keywords(load_keywords(), overrides)?;
```

どちらのファイル形式も [キーワードデータベース](docs/keywords.ja.md) で説明しています．

## ドキュメント

- [ライブラリ API](docs/library.ja.md) — 型・関数と MeCab 分かち書き
- [キーワードデータベース](docs/keywords.ja.md) — JSON 形式，スコアの尺度，独自ファイルの使い方
- [照合の仕組み](docs/architecture.ja.md) — 英語・日本語それぞれの照合経路と，辞書の取得・キャッシュ
- [2.0 への移行](docs/migration-2.0.ja.md) — 破壊的な API 変更と置き換え方法

## ライセンス

MIT．[LICENSE](LICENSE) を参照してください．
