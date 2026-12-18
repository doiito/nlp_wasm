# テキストガード · TextGuard
<div align="center">

**Rust + WebAssembly で作られたローカルファーストの中国語テキストガード** [![Star on GitHub](https://img.shields.io/github/stars/doiito/nlp_wasm?style=flat)](https://github.com/doiito/nlp_wasm)

*禁止語の正確な位置特定 · N-gram 誤字チェック · 曖昧検索 · 類似文書検索 · 抽出的要約*

[![Rust](https://img.shields.io/badge/Rust-1.98-orange.svg)](https://www.rust-lang.org/)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-wasm32-654FF0.svg)](https://webassembly.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.9-blue.svg)](https://www.typescriptlang.org/)
[![Vite](https://img.shields.io/badge/Vite-8-646CFF.svg)](https://vite.dev/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

---

[**English**](README.md) · [**简体中文**](README.zh.md) · [**日本語**](README.ja.md)

</div>

---

**開発状況（2026-12-18）：** TextGuard は v0.1.0 のエンジニアリングプレビューです。同梱の禁止語リスト、標準辞書、バイグラムモデル、文書ライブラリは API のデモ用データであり、**本番のコンテンツ審査にそのまま使用しないでください**。

---

## TextGuard とは？

**TextGuard（テキストガード）** は、中国語テキスト処理でよく使われる 5 つの機能を、Rust で実装して **WebAssembly** にコンパイルした 1 つのコアモジュールにまとめたものです。

- **禁止語の正確な位置特定**：バイト・文字・行・列の 4 種類の座標を返す
- **N-gram 誤字チェック**：スコア順の修正候補を提示
- **曖昧検索**：単語の先頭を間違えても辞書から候補を検索
- **類似テキスト検索**：文字 N-gram のコサイン類似度を利用
- **抽出的記事要約**：選択された各文を原文位置へマッピング

計算はすべてブラウザー内で完結します。Rust/WASM のファサードは文字列だけを受け取り、データの読み込みは JavaScript 側が完全に制御します。自前のサーバーから辞書を取得したり、ローカルファイルを読み込んだり、組み込みのデフォルトデータを使ったりでき、テキストを外部へ送信する必要はありません。

> *「5 つのテキスト機能を 1 つの WASM モジュールに。テキストはブラウザーの外へ出ない。」*

### コアアーキテクチャ

| レイヤー | 技術 | 役割 |
|----------|------|------|
| **禁止語マッチング** | `daachorse` ダブル配列 Aho-Corasick | 複数パターンの完全一致と重複ヒット処理 |
| **分词** | `jieba-rs` + カスタム辞書 | 中国語の単語分割とカスタム語彙への対応 |
| **誤字判定モデル** | 文字バイグラムコーパス + 辞書候補 | 低頻度バイグラム検出と編集距離 1 の候補提案 |
| **曖昧検索** | 文字転置インデックス + Dice + Levenshtein | 誤字に強い辞書検索 |
| **類似文書検索** | 文字 N-gram コサイン類似度 | 短文向けの文書検索 |
| **記事要約** | `lede` 0.5.1 + jieba 疑似単語変換 | 決定的な抽出的要約と文字数予算による文選択 |
| **位置マッピング** | `TextIndex` | UTF-8 バイト、Unicode 文字、1 始まりの行・列 |
| **WASM 境界** | `wasm-bindgen` + `serde-wasm-bindgen` | 型付き TS ファサードと通常の JS オブジェクト返却 |
| **デモ・テスト** | Vite + TypeScript + Playwright | インタラクティブなデモ画面とブラウザー E2E テスト |

---

## 🔧 ハイライト

### 1. 4 種類の座標を返す禁止語の位置特定
`DoubleArrayAhoCorasick<u32>` が入力を 1 回走査し、**重複するすべてのヒット**を返します。各ヒットには UTF-8 バイト範囲、Unicode 文字オフセット、1 始まりの行・列番号、さらにカテゴリ、リスクレベル（1–3）、備考が含まれます。`detectSensitiveUnique()` は「最左最長」の重複除去済み結果を返し、UI のハイライトに適しています。

### 2. 自然な語の組み合わせを誤検出しない N-gram 誤字チェック
`jieba-rs` でテキストを分割し、辞書にない複数文字の漢字トークンと、隣接する単文字トークンのペアを検査します。コーパス上で低頻度または未出現の隣接バイグラムが含まれ、**かつ**辞書に同じ長さで編集距離 1（置換または隣接文字の入れ替え）の候補があり、疑わしい位置をカバーできる場合にのみ報告します。候補は頻度、先頭・末尾文字の一致、内部バイグラム、前後文脈のバイグラムでスコア付けし、上位 5 件を返します。`这是` や `很好` のような通常の組み合わせは誤判定しません。

### 3. 単語の先頭を間違えてもヒットする曖昧検索
頻度 50 以上かつ長さ 2 以上の辞書語について、重複を除いた各文字を `daachorse` の文字転置インデックスに登録します。検索時は 1 文字でも一致すれば候補を取得できるため、先頭文字を間違えてもヒットします。その後、Levenshtein 距離と Sørensen–Dice の文字 N-gram 類似度で再ランキングします。結果にはスコア、頻度、編集距離が含まれます。

### 4. 短文向けの類似文書検索
文書のタイトルと本文を漢字および小文字 ASCII 英数字に正規化し、文字 N-gram の頻度ベクトルに変換します。クエリはコサイン類似度で順位付けされ、id、タイトル、本文、タグ、スコアとともに返されます。

### 5. `lede` を中国語向けに適応した抽出的記事要約
`lede` 0.5.1 の決定的な TF-IDF / 位置 / 長さの総合スコアと、文字数予算による文選択を利用します。中国語は jieba で文を分割・単語分割し、ストップワードを除去したうえで、内容語を初出順に小文字ラテン文字の疑似トークンへ変換してスコア付けします。英語は `lede` 本来の文分割とスコアリングをそのまま使用します。選択された各文は**原文のまま**、`byte/char/line/column` の位置情報付きで返され、元の順序で連結されます。要約は決定的で、`auto` / `zh` / `en` の言語指定に対応し、目標文字数は 20–20000 にクランプされます（既定値 240）。予算が 1 文にも満たない場合は、最高スコアの文を切り詰めて `truncated: true` を付けます。

### 6. 実行時のデータ読み込みとカスタム辞書
すべてのデータセットは実行時に置換または追記できます。

- `loadLexicon` / `addLexicon`：jieba の単語分割、誤字候補、曖昧検索インデックスを即座に再構築します。
- `loadSensitiveJsonl` / `addSensitiveJsonl`：禁止語を置換またはマージします。
- `loadBigrams`：バイグラム言語モデルを置換します。
- `loadDocumentsJsonl`：類似文書検索の文書ライブラリを置換します。

TypeScript ラッパーは URL 読み込み（`loadFromUrls`、`addLexiconFromUrl`、`addSensitiveFromUrl`）、`File.text()` 用ヘルパー、型定義も提供します。カスタム辞書の追記は、単語分割、修正候補、曖昧検索、中国語要約に即座に反映されます。

### 7. すぐに使えてオフラインにも強い
デフォルトデータはコンパイル時に WASM モジュールへ埋め込まれます（`lexicon.txt`：20000 語、`bigram_counts.txt`：41725 ペア、サンプル禁止語 30 件、サンプル文書 10 件）。そのため、ネットワークリクエストなしで `new TextGuard()` を利用できます。デモ画面はその後 JavaScript で `/data/` のデータに置き換え、サンプルカスタム辞書の追記やローカルファイルのインポートにも対応します。

### 8. 監査可能な座標、安全な Rust、バックエンド不要
`TextIndex` は文字と行の開始オフセットを事前計算し、複数行の UTF-8 テキストでも O(log n) で座標を変換します。すべての結果は `serde-wasm-bindgen` の `json_compatible` モードで通常の JS オブジェクトにシリアライズされます（`BigInt` なし）。コア crate は unsafe コードを禁止し（`unsafe_code = "forbid"`）、未使用の `must_use` 結果を拒否し、Clippy チェックを有効にしています。

---

## 🚀 クイックスタート

### 前提条件

- Rust `1.98.1`（`wasm32-unknown-unknown` ターゲットを含む、`rust-toolchain.toml` で固定）
- `wasm-pack`
- Node.js 22 以上
- Python 3（任意のデータ整合性チェック用）

### デモを起動する

```bash
git clone https://github.com/doiito/nlp_wasm.git
cd nlp_wasm
npm install
npm run dev          # wasm-pack で WASM をビルドしてから Vite を localhost:5178 で起動
```

その他のコマンド：

```bash
npm run build        # WASM + TypeScript 型チェック + 本番ビルド（dist/）
npm run preview      # 本番ビルドを localhost でプレビュー
npm run typecheck    # TypeScript 型チェックのみ
```

### オフライン / ミラービルド

リポジトリの `.cargo/config.toml` は crates.io を `rsproxy` スパースミラーに向けています。初回の `cargo fetch` 後はオフラインでビルドできます。

```bash
cargo test --offline
CARGO_NET_OFFLINE=true npm run build:wasm
```

環境に応じて、このミラー設定を削除または変更してください。

---

## 🧩 使い方

```ts
import { TextGuardClient } from './src/index';

const guard = await TextGuardClient.create();
const data = (name: string) => new URL(`data/${name}`, document.baseURI).href;

await guard.loadFromUrls({
  lexicon: data('lexicon.txt'),                       // 辞書を置換
  sensitive: data('sensitive_words.jsonl'),           // 禁止語を置換
  bigrams: data('bigram_counts.txt'),                 // N-gram モデルを置換
  documents: data('documents.jsonl'),                 // 文書ライブラリを置換
  customLexicon: data('lexicon.custom.example.txt'),  // カスタム語を追記
});

guard.detectSensitiveUnique('请加微信，扫码领取福利');
guard.checkSpelling('我门去公园散步，请测式一下');
guard.fuzzySearch('测式', 8);
guard.similarText('Rust WebAssembly 浏览器本地运行', 5);
guard.segment('我们去公园散步');

const summary = guard.summarizeArticle(articleText, { maxChars: 240, language: 'auto' });
console.log(summary.summary);
for (const sentence of summary.selected) {
  // 行・列は 1 始まり、char/byte は半開区間です。
  console.log(sentence.span.line, sentence.span.column, sentence.text);
}
```

`<input type="file">` の `File.text()` を読み込んで `addLexiconFromText`、`addSensitiveFromText`、`loadDocumentsFromText` を呼び出すこともできます。

### WASM ファサード API

| メソッド | 説明 |
| --- | --- |
| `detectSensitive(text)` | 重複を含むすべての禁止語ヒット |
| `detectSensitiveUnique(text)` | 最左最長・非重複ヒット（ハイライト用） |
| `checkSpelling(text)` | 誤字問題と最大 5 件の候補提案 |
| `fuzzySearch(query, limit)` | 誤字に強い辞書の曖昧検索 |
| `similarText(query, limit)` | 類似文書検索 |
| `segment(text)` | jieba による単語分割と byte/char オフセット |
| `loadLexicon(source)` / `addLexicon(source)` | 辞書の置換 / 追記 |
| `loadSensitiveJsonl(source)` / `addSensitiveJsonl(source)` | 禁止語の置換 / 追記 |
| `loadBigrams(source)` | 文字バイグラムモデルの置換 |
| `loadDocumentsJsonl(source)` | 文書ライブラリの置換 |
| `summarizeArticle(text, maxChars, language)` | 抽出的要約。`selected[]` に原文位置付き |
| `stats()` | 現在のデータ件数 |
| `version()` | TextGuard コンポーネントのバージョン |
| `ledeVersion()` | 組み込み `lede` のバージョン |

`TextGuardClient` はこれらのメソッドを TypeScript 型、遅延 WASM 初期化、URL ローダー、`dispose()` でラップします。すべての結果は `serde-wasm-bindgen` の `json_compatible` モードでシリアライズされ、`BigInt` は含まれません。

### データ形式

| データ | 形式 |
| --- | --- |
| 標準 / カスタム辞書 | 1 行に `word<TAB>freq`。空白区切りや単語のみも可（頻度は既定 1）。`#` で始まる行はコメント |
| 禁止語 | JSONL：`{"word":"加微信","category":"广告导流","level":2,"note":"站外引流"}`。1 行 1 語も可 |
| 文書 | JSONL：`{"id":1,"title":"...","text":"...","tags":["..."]}` |
| N-gram モデル | 1 行に `bigram<TAB>count`（漢字 2 文字、頻度 3 以上） |

---

## 📁 プロジェクト構成

```text
nlp_wasm/
├─ crates/textguard-core/
│  ├─ src/
│  │  ├─ data.rs        # JSONL / 辞書 / バイグラム解析 + 組み込みデフォルト
│  │  ├─ index.rs       # byte ↔ char ↔ line/column 変換
│  │  ├─ ngram.rs       # 漢字判定、文字 N-gram、Levenshtein、Dice
│  │  ├─ sensitive.rs   # daachorse Aho-Corasick 禁止語マッチャー
│  │  ├─ sentence.rs    # 中国語・英語の文分割と原文位置
│  │  ├─ spell.rs       # jieba-rs 単語分割 + バイグラム誤字チェック
│  │  ├─ summary.rs     # lede スコアリング、予算選択、抽出的要約
│  │  ├─ fuzzy.rs       # 曖昧検索 + 類似テキストのコサイン検索
│  │  ├─ model.rs       # シリアライズ可能な結果型
│  │  ├─ error.rs       # 型付きエラー
│  │  └─ lib.rs         # wasm-bindgen ファサード
│  └─ pkg/              # wasm-pack 出力（gitignore 対象）
├─ public/data/         # ブラウザーデモが実行時に取得するデータ
│  ├─ lexicon.txt               # word<TAB>freq
│  ├─ bigram_counts.txt         # bigram<TAB>count（count >= 3）
│  ├─ sensitive_words.jsonl
│  ├─ documents.jsonl
│  ├─ lexicon.custom.example.txt
│  └─ ATTRIBUTION.md
├─ src/index.ts         # TS ラッパー：遅延初期化 + 型 + URL ローダー
├─ demo/                # デモ画面のロジックとスタイル
├─ scripts/verify_data.py
├─ tests/browser/       # Playwright E2E
├─ THIRD_PARTY_NOTICES.md
├─ LICENSES/Apache-2.0.txt
├─ LICENSE
└─ index.html
```

---

## 🧪 テスト

```bash
npm run test:rust      # Rust ユニットテスト 41 件
npm run verify:data    # データファイルと件数の検証
npm run test:e2e       # WASM ビルド + 型チェック + Vite ビルド + Playwright E2E
```

現在のベースライン：

- `cargo test --offline`：**41 件成功**
- `python3 scripts/verify_data.py`：**20000 語 / 41725 バイグラム / 禁止語 30 件 / 文書 10 件 / カスタム語 19 件、すべて合格**
- Playwright ブラウザー E2E：**3 件成功**

E2E はサーバーデータの読み込み、禁止語の行・列位置、誤字 3 種（`我门`、`测式`、`需耍`）、曖昧検索、類似文書検索、jieba 単語分割、カスタム辞書のマージとファイルインポート、中国語・英語の要約と原文位置をカバーします。Playwright 同梱の Chromium が環境に合わない場合は、E2E 実行前に環境変数 `PLAYWRIGHT_CHROMIUM_PATH` で Chromium の実行ファイルを指定してください。

---

## ⚠️ 既知の制限

- 誤字候補はヒューリスティックな順位付けであり、Top-1 を保証しません。UI は上位 5 件を表示し、「先頭文字の保持 + 頻度」を優先する考え方です。
- 組み込みバイグラムモデルは限られた Tatoeba 中国語文コーパス（CC BY 2.0 FR）から作られています。本番ではドメインコーパスから `bigram_counts.txt` を再生成し、`loadBigrams` で置き換えてください。
- 要約は**抽出的**であり生成的ではありません。要約文は原文からそのまま取り出され、書き換えられません。中国語の文分割はヒューリスティックな規則のため、専門的な略語や特殊なレイアウトでは調整が必要な場合があります。
- 中国語要約の品質は jieba 辞書に依存します。専門分野の語は `addLexicon` で追加してください。
- 目標文字数が 1 文全体にも満たない場合、最高スコアの文が切り詰められ、`truncated: true` が付きます。
- 既定の `wasm-pack --no-opt` 成果物は約 2.5 MB（gzip 約 0.95 MB）で、`lede + regex` が約 1 MB を占めます。binaryen を導入すると `--no-opt` を外して縮小できます。
- 同梱の禁止語リスト、辞書、文書はデモ用データです。実際の運用前に準拠したデータソースへ置き換えてください。

---

## 📚 データ出典とライセンス

詳細は [`public/data/ATTRIBUTION.md`](public/data/ATTRIBUTION.md) を参照してください。

- 標準辞書：[jieba](https://github.com/fxsjy/jieba) の `dict.txt` から生成（MIT）。
- バイグラム統計：[Tatoeba](https://tatoeba.org/) の中国語文コーパスから統計（CC BY 2.0 FR）。
- `lede` 0.5.1 は Apache-2.0 ライセンスの未改変 crate 依存として使用しています。告知は [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)、全文は [`LICENSES/Apache-2.0.txt`](LICENSES/Apache-2.0.txt) を参照してください。
- プロジェクトのソースコードは [MIT License](LICENSE) です。

---

## 🗺️ ロードマップ

**v0.1.x — エンジニアリングプレビュー（現在）**
- 5 つのテキスト機能を備えた Rust/WASM コア、型付き TypeScript ラッパー、インタラクティブデモ、Rust ユニットテスト、データ検証、Playwright E2E

**今後の候補**
- しきい値と候補スコア重みの設定可能化
- 大規模辞書・長文処理の Web Worker へのオフロード
- 追加の言語プリセットとドメインコーパス構築ツール
- カスタム辞書・禁止語セットのインポート / エクスポート補助

---

## 🤝 コントリビューション

Issue、機能提案、PR を歓迎します。

- **バグ報告 / アイデア提案**：[GitHub Issues](https://github.com/doiito/nlp_wasm/issues)
- **PR の送り方**：Fork → 機能ブランチ → `main` へ PR

```bash
git checkout -b feat/my-feature
# 変更を実装
cargo fmt --check
cargo clippy --all-targets -- -D warnings
npm test
```

---

<div align="center">

TextGuard が役に立ったら、ぜひ Star ⭐ をお願いします — ブラウザーのためのローカルファーストなテキストツール集。

[![GitHub stars](https://img.shields.io/github/stars/doiito/nlp_wasm.svg?style=social&label=Star)](https://github.com/doiito/nlp_wasm)

</div>
