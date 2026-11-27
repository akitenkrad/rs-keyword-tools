[English](keywords.md) | **日本語**

# キーワードデータベース

データベースは JSON の配列です．各要素が 1 つのキーワードを表します．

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

独自のファイルは `load_keywords_from_path("path/to/keywords.json")` で読み込めます．同梱のものは `load_keywords()` から使えます．

## フィールド

| フィールド | 型 | 意味 |
|---|---|---|
| `word` | 文字列 | 照合する語．英語の照合は大文字小文字を区別しません |
| `alias` | 文字列 | 表示名．通常は `word` と同じ．表記ゆれを正規名に寄せるのに使います（`Open AI` の alias は `OpenAI`） |
| `score` | 整数 | 興味度の重み．後述します |
| `language` | `English` \| `Japanese` | どちらの言語の語か．メタデータであり，照合の絞り込みには使われません |
| `category` | 文字列 | 自由形式のカテゴリ名．規則は後述 |

`score` は符号付き整数で，浮動小数点数ではありません．

外部キーワードファイルでは `word`，`score`，`language` が必須です．`alias` を省略すると `word` と同じ値になり，`category` を省略すると `Other` になります．カテゴリは JSON 文字列でなければならず，周囲の空白を除いたあとに空ならエラーです．

組み込みの `Category` variant を持つ名前は `MachineLearning`，`NaturalLanguageProcessing`，`Security`，`Organization`，`ComputerVision`，`Item`，`Topic`，`Task`，`Other` の 9 種類です．これらの判定は大文字小文字を区別した完全一致です．それ以外の名前は `Category::Custom` として保持されるため，`"security"` は `Security` ではなく独自カテゴリになります．シリアライズすると同じカテゴリ名が書き戻されます．`KeywordOverride.category` にも同じ規則を適用します．

## 上書きファイル

上書きファイルも JSON 配列ですが，`word` 以外のフィールドは省略できます．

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

`load_overrides_from_path` または `load_overrides_from_reader` で読み込み，同梱データベースとともに `merge_keywords` へ渡します．`word` は大文字小文字を区別せずに照合され，一致した既存項目では，上書きファイルにあるフィールドだけが置き換わります．`disabled: true` は一致した同梱項目を除き，一致する項目が無ければ何もしません．新規項目には `score` と `language` が必要で，省略した `alias` と `category` には通常の外部キーワードと同じ既定値が入ります．同じ語を複数回指定した場合は最後のレコードが使われ，新規項目は最初に現れた順で元のデータベースの後ろに並びます．

## スコアの尺度

スコアは文書を順位付け・絞り込むための **興味度の重み** であって，その語が一般にどれだけ重要かを表す中立的な指標ではありません．テキスト中で見つかったキーワードのスコアを合計するとシグナルとノイズが分離できるので，そのために負の値が存在します．同梱のデータベースではスコアは -30 から 10 の範囲にあります．

| スコア | 意味 | 同梱データベースの例 |
|---|---|---|
| `10` | 中核的な対象領域と，現行世代のフロンティアモデル | `Anomaly Detection`，`Prompt Injection`，`Agent Skills`，`GPT-6.2 Astra` |
| `5`–`8` | 関連の強い技術語，セキュリティ実務，主要ツール，1 つ前の世代のモデル | `Zero Trust`，`vLLM`，`EDR`，`Claude Opus 5`（8） |
| `6` | 一般的な NLP・機械学習のタスクと手法．残すが中核ではない | `Named Entity Recognition`，`Machine Translation`，`Transfer Learning` |
| `5` | コンピュータビジョン，XR，メディア生成，歴史的なマルウェア | `Object Detection`，`Virtual Reality`，`ILOVEYOU` |
| `1`–`4` | 周辺的な技術語，企業，ハードウェア，2 世代以上前のモデル | `Microsoft`，`TSMC`，`CVE`，`GPT-4`（3） |
| `0` | 中立，または一般的すぎて重み付けできない | `Benchmark`，`Machine Learning`，`Dataset` |
| 負値 | 抑制したいノイズ．買い物，ガジェットレビュー，ゲーム，まとめ記事 | `ねとらぼ`（-30），`買いもの`（-16），`3選`（-10），`G-STAR`（-8） |

同梱のスコアは特定の関心（AIセキュリティ，異常検知，マルチエージェント・社会シミュレーション，LLM，AI エージェント）を反映したものです．出発点として扱い，目的に合わせて付け直してください．

### 曖昧な略語

大文字小文字を区別せずに照合される短い略語は，普通の単語と衝突します．`APT` は "apt" に，`SOAR` は "soar"・"soared"・"soaring" に一致します．同梱のデータベースはこうした項目をスコア `1` に抑え，重みは曖昧でない完全形の側に置いています（`Advanced Persistent Threat` が 8，`Security Orchestration` が 10）．独自に追加するときも同じ方針に従ってください．

## 同梱データベースの内容

2,134 件．英語 1,557 件，日本語 577 件です．

同梱項目はすべて組み込みカテゴリを使っており，`Custom` は 0 件です．

| カテゴリ | 件数 |
|---|---|
| `Topic` | 552 |
| `NaturalLanguageProcessing` | 477 |
| `MachineLearning` | 453 |
| `Security` | 316 |
| `Organization` | 158 |
| `Item` | 123 |
| `ComputerVision` | 43 |
| `Other` | 12 |

## 並び順

項目は `word` の大文字小文字を無視した昇順で，両言語を混ぜた 1 つのリストとして並んでいます．かなは五十音順，漢字は Unicode コードポイント順になりますが，これらの文字種では結局どちらも全体をコードポイント順に並べることと同じです．コードは並び順に依存していません．差分を読みやすく保つためのものです．

漢字のコードポイントを調べるには次のようにします．

```bash
printf '%04X\n' "'漢"
```

## 二重計上を避ける

同じテキストに一致する項目が 2 つあれば両方が報告され，スコアも両方加算されます．これは次のように意図せず起こりがちです．

- **同じ語の重複．** `word` が同一のレコードが 2 件あると，それぞれ独立に照合されます．
- **表記ゆれ．** `word` 中の空白やハイフンは省略可能な区切りとして扱われるため，`Cyber Attack` は既に "CyberAttack" にも "Cyber-Attack" にも一致します．別途 `CyberAttack` を登録しても，ヒットが 2 件になるだけです．
- **大文字小文字の違い．** 英語の照合は大文字小文字を区別しないので，`Synthetic Data` と `synthetic data` は同じパターンです．
- **語の包含関係．** `OWASP` は "OWASP Top 10" の内側にも一致します．これは意図的な場合も多いので，スコアが加算されることだけ意識しておいてください．

同梱のデータベースには，上の 3 種類の重複はありません．
