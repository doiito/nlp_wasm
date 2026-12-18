# TextGuard · 文本守卫
<div align="center">

**A local-first Chinese text guard built with Rust + WebAssembly** [![Star on GitHub](https://img.shields.io/github/stars/doiito/nlp_wasm?style=flat)](https://github.com/doiito/nlp_wasm)

*Sensitive-word localization · N-gram spelling checks · Fuzzy search · Similar-text recall · Extractive summarization*

[![Rust](https://img.shields.io/badge/Rust-1.98-orange.svg)](https://www.rust-lang.org/)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-wasm32-654FF0.svg)](https://webassembly.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.9-blue.svg)](https://www.typescriptlang.org/)
[![Vite](https://img.shields.io/badge/Vite-8-646CFF.svg)](https://vite.dev/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

---

[**English**](README.md) · [**简体中文**](README.zh.md) · [**日本語**](README.ja.md)

</div>

---

**Status (2026-12-18):** TextGuard is a v0.1.0 engineering preview. The bundled sensitive-word list, lexicon, bigram model, and documents are demo data for showcasing the API — **do not use them directly for production content moderation**.

---

## What Is TextGuard?

**TextGuard** packages five practical Chinese text-processing capabilities into a single Rust core compiled to **WebAssembly**:

- **Sensitive-word localization** with byte / char / line / column coordinates
- **N-gram spelling checks** with ranked correction candidates
- **Fuzzy lexicon search** that survives typos at the start of a word
- **Similar-text recall** using character N-gram cosine similarity
- **Extractive article summarization** with source-position mapping for every selected sentence

All computation happens locally in the browser. The Rust/WASM facade only accepts plain strings, so your JavaScript application stays in control of data loading — fetch dictionaries from your own server, import local files, or call the embedded defaults and never send text anywhere.

> *"Five text tools, one WASM module, zero text leaving the browser."*

### Core Architecture

| Layer | Technology | Role |
|-------|------------|------|
| **Sensitive-word matching** | `daachorse` double-array Aho-Corasick | Multi-pattern exact matching with overlap handling |
| **Tokenization** | `jieba-rs` + custom dictionary | Chinese segmentation and custom-word aware analysis |
| **Spelling model** | Character bigram corpus + lexicon candidates | Low-frequency bigram detection and edit-distance-1 suggestions |
| **Fuzzy search** | Character inverted index + Dice + Levenshtein | Typo-tolerant lexicon lookup |
| **Similar-text recall** | Character N-gram cosine similarity | Short-text document retrieval |
| **Summarization** | `lede` 0.5.1 + jieba shadow words | Deterministic extractive summary with char-budget selection |
| **Position mapping** | `TextIndex` | UTF-8 byte, Unicode scalar, 1-based line/column spans |
| **WASM boundary** | `wasm-bindgen` + `serde-wasm-bindgen` | Typed JS facade returning plain JS objects |
| **Demo & E2E** | Vite + TypeScript + Playwright | Interactive workbench and browser tests |

---

## 🔧 Key Highlights

### 1. Sensitive-Word Localization with Four Coordinates
`DoubleArrayAhoCorasick<u32>` scans the input once and returns **every overlapping match**. Each hit carries a UTF-8 byte range, Unicode character offsets, and 1-based line/column numbers, plus category, risk level (1–3), and note metadata. `detectSensitiveUnique()` applies leftmost-longest deduplication for clean UI highlighting.

### 2. N-gram Spelling Checks That Avoid Normal Collocations
The checker splits text with `jieba-rs` and examines unknown multi-character Han tokens as well as adjacent single-character token pairs. A window is reported only when it contains a low-support character bigram from the corpus **and** the lexicon contains a same-length edit-distance-1 candidate (substitution or adjacent transposition) that covers the suspicious position. Candidates are scored by frequency, shared prefix/suffix, internal bigrams, and surrounding context, returning the Top 5 suggestions. Common phrases such as `这是` and `很好` are left alone.

### 3. Fuzzy Search That Survives Prefix Typos
Each lexicon word with frequency ≥ 50 and length ≥ 2 contributes its unique characters to a `daachorse` inverted index. A query recalls candidates through any matching character — even when the first character is wrong — then reranks them with Levenshtein distance and Sørensen–Dice character N-gram similarity. Results include score, word frequency, and edit distance.

### 4. Similar-Text Recall for Short Documents
Documents are normalized to Han and lowercase ASCII alphanumeric characters and indexed as character N-gram frequency vectors. Queries are ranked by cosine similarity and returned with id, title, text preview, tags, and score.

### 5. Extractive Summarization with `lede`, Localized for Chinese
`lede` 0.5.1 supplies deterministic TF-IDF / position / length composite scoring and character-budget sentence selection. TextGuard adapts Chinese input by segmenting sentences with jieba, filtering stop words, and mapping content words to lowercase Latin shadow tokens before scoring. English text uses `lede`'s native sentence splitter and scoring directly. Every selected sentence is returned **verbatim with its original span** (byte/char/line/column), preserving source order. The summary is deterministic, supports `auto` / `zh` / `en` language selection, clamps the target budget to 20–20000 characters (default 240), and marks a `truncated` sentence when the budget cannot fit one complete sentence.

### 6. Runtime Data Loading and Custom Dictionaries
Every dataset can be replaced or extended at runtime:

- `loadLexicon` / `addLexicon` rebuild jieba segmentation, spelling candidates, and the fuzzy index immediately.
- `loadSensitiveJsonl` / `addSensitiveJsonl` replace or merge sensitive phrases.
- `loadBigrams` replaces the bigram language model.
- `loadDocumentsJsonl` replaces the recall document library.

The TypeScript wrapper adds URL-based loading (`loadFromUrls`, `addLexiconFromUrl`, `addSensitiveFromUrl`), `File.text()` helpers, and typed results. Custom dictionary additions immediately affect segmentation, correction candidates, fuzzy search, and Chinese summarization.

### 7. Works Out of the Box, Offline-Friendly
Default data is embedded into the WASM module at compile time (`lexicon.txt`: 20,000 words, `bigram_counts.txt`: 41,725 pairs, 30 sample sensitive words, 10 sample documents), so `new TextGuard()` is usable without any network request. The demo then replaces the embedded data from `/data/` via JavaScript, and also supports appending a sample custom dictionary or importing local files.

### 8. Auditable Positions, Safe Rust, No Backend
`TextIndex` precomputes character and line start offsets for O(log n) coordinate lookup across multi-line UTF-8 text. All results serialize through `serde-wasm-bindgen` with `json_compatible` into plain objects (no `BigInt`). The core crate forbids unsafe code (`unsafe_code = "forbid"`), denies unused `must_use` results, and enables Clippy checks.

---

## 🚀 Quick Start

### Prerequisites

- Rust `1.98.1` with the `wasm32-unknown-unknown` target (pinned by `rust-toolchain.toml`)
- `wasm-pack`
- Node.js 22+
- Python 3 (for the optional data integrity script)

### Run the Demo

```bash
git clone https://github.com/doiito/nlp_wasm.git
cd nlp_wasm
npm install
npm run dev          # builds WASM with wasm-pack, then starts Vite on localhost:5178
```

Other commands:

```bash
npm run build        # WASM + TypeScript type check + production build into dist/
npm run preview      # preview the production build on localhost
npm run typecheck    # TypeScript only
```

### Offline / Mirrored Builds

The repository includes `.cargo/config.toml` pointing crates.io at the `rsproxy` sparse mirror. After the first `cargo fetch`, dependencies can be built offline:

```bash
cargo test --offline
CARGO_NET_OFFLINE=true npm run build:wasm
```

Remove or replace the mirror configuration if your environment prefers crates.io directly.

---

## 🧩 Usage

```ts
import { TextGuardClient } from './src/index';

const guard = await TextGuardClient.create();
const data = (name: string) => new URL(`data/${name}`, document.baseURI).href;

await guard.loadFromUrls({
  lexicon: data('lexicon.txt'),                       // replace lexicon
  sensitive: data('sensitive_words.jsonl'),           // replace sensitive words
  bigrams: data('bigram_counts.txt'),                 // replace N-gram model
  documents: data('documents.jsonl'),                 // replace document library
  customLexicon: data('lexicon.custom.example.txt'),  // append custom words
});

guard.detectSensitiveUnique('请加微信，扫码领取福利');
guard.checkSpelling('我门去公园散步，请测式一下');
guard.fuzzySearch('测式', 8);
guard.similarText('Rust WebAssembly 浏览器本地运行', 5);
guard.segment('我们去公园散步');

const summary = guard.summarizeArticle(articleText, { maxChars: 240, language: 'auto' });
console.log(summary.summary);
for (const sentence of summary.selected) {
  // line/column are 1-based; char/byte ranges are half-open.
  console.log(sentence.span.line, sentence.span.column, sentence.text);
}
```

You can also read a local `<input type="file">` with `File.text()` and call `addLexiconFromText`, `addSensitiveFromText`, or `loadDocumentsFromText`.

### WASM Facade API

| Method | Description |
| --- | --- |
| `detectSensitive(text)` | All overlapping sensitive-word hits |
| `detectSensitiveUnique(text)` | Leftmost-longest, non-overlapping hits (for highlighting) |
| `checkSpelling(text)` | Spelling issues and up to 5 ranked suggestions |
| `fuzzySearch(query, limit)` | Typo-tolerant lexicon search |
| `similarText(query, limit)` | Similar-document recall |
| `segment(text)` | jieba segmentation with byte/char offsets |
| `loadLexicon(source)` / `addLexicon(source)` | Replace / append lexicon |
| `loadSensitiveJsonl(source)` / `addSensitiveJsonl(source)` | Replace / append sensitive words |
| `loadBigrams(source)` | Replace character bigram model |
| `loadDocumentsJsonl(source)` | Replace document library |
| `summarizeArticle(text, maxChars, language)` | Extractive summary; `selected[]` carries original spans |
| `stats()` | Current dataset sizes |
| `version()` | TextGuard component version |
| `ledeVersion()` | Embedded `lede` version |

`TextGuardClient` wraps these methods with TypeScript types, lazy WASM initialization, URL loaders, and `dispose()`. All results are serialized with `serde-wasm-bindgen`'s `json_compatible` mode, so there are no `BigInt` values.

### Data Formats

| Data | Format |
| --- | --- |
| Standard / custom lexicon | One `word<TAB>freq` per line; spaces and bare words are also accepted (freq defaults to 1); `#` starts a comment |
| Sensitive words | JSONL: `{"word":"加微信","category":"广告导流","level":2,"note":"站外引流"}`; one word per line is also accepted |
| Documents | JSONL: `{"id":1,"title":"...","text":"...","tags":["..."]}` |
| N-gram model | One `bigram<TAB>count` per line (two Han characters, count ≥ 3) |

---

## 📁 Project Structure

```text
nlp_wasm/
├─ crates/textguard-core/
│  ├─ src/
│  │  ├─ data.rs        # JSONL / lexicon / bigram parsers + embedded defaults
│  │  ├─ index.rs       # byte ↔ char ↔ line/column mapping
│  │  ├─ ngram.rs       # Han detection, character N-grams, Levenshtein, Dice
│  │  ├─ sensitive.rs   # daachorse Aho-Corasick sensitive-word matcher
│  │  ├─ sentence.rs    # Chinese/English sentence splitting with spans
│  │  ├─ spell.rs       # jieba-rs segmentation + bigram spelling checks
│  │  ├─ summary.rs     # lede scoring, budget selection, extractive summary
│  │  ├─ fuzzy.rs       # fuzzy search + similar-text cosine recall
│  │  ├─ model.rs       # serializable result types
│  │  ├─ error.rs       # typed errors
│  │  └─ lib.rs         # wasm-bindgen facade
│  └─ pkg/              # wasm-pack output (gitignored)
├─ public/data/         # runtime data fetched by the browser demo
│  ├─ lexicon.txt               # word<TAB>freq
│  ├─ bigram_counts.txt         # bigram<TAB>count (count >= 3)
│  ├─ sensitive_words.jsonl
│  ├─ documents.jsonl
│  ├─ lexicon.custom.example.txt
│  └─ ATTRIBUTION.md
├─ src/index.ts         # TypeScript wrapper: lazy init + types + URL loaders
├─ demo/                # demo page logic and styles
├─ scripts/verify_data.py
├─ tests/browser/       # Playwright E2E tests
├─ THIRD_PARTY_NOTICES.md
├─ LICENSES/Apache-2.0.txt
├─ LICENSE
└─ index.html
```

---

## 🧪 Testing

```bash
npm run test:rust      # 41 Rust unit tests
npm run verify:data    # validate data files and counts
npm run test:e2e       # WASM build + typecheck + Vite build + Playwright E2E
```

Current baseline:

- `cargo test --offline`: **41 passed**
- `python3 scripts/verify_data.py`: **20000 words / 41725 bigrams / 30 sensitive rows / 10 docs / 19 custom words — all checks passed**
- Playwright browser E2E: **3 passed**

E2E coverage includes server data loading, sensitive-word localization with line/column positions, typo detection (`我门`, `测式`, `需耍`), fuzzy search, similar-text recall, jieba segmentation, custom lexicon merging and file import, Chinese/English article summary, and summary source spans. If your bundled Chromium is incompatible, set `PLAYWRIGHT_CHROMIUM_PATH` to a Chromium executable before running E2E.

---

## ⚠️ Known Boundaries

- Spelling correction is heuristic ranking and does not guarantee a Top-1 hit; the UI shows Top-5 suggestions and favors keeping the first character + frequency.
- The embedded bigram model is derived from a limited Tatoeba Chinese sentence corpus (CC BY 2.0 FR). For production domains, regenerate `bigram_counts.txt` from your own corpus and replace it with `loadBigrams`.
- Summarization is **extractive**, not generative: summary sentences come directly from the source and are never rewritten. Chinese sentence splitting uses heuristic rules, so specialized abbreviations or unusual formatting may need domain tuning.
- Chinese summary quality depends on the jieba dictionary; add domain terms with `addLexicon`.
- When the requested character budget cannot fit one complete sentence, the highest-scoring sentence is truncated to the budget and marked `truncated: true`.
- The default `wasm-pack --no-opt` artifact is roughly 2.5 MB (about 0.95 MB gzipped); `lede + regex` adds about 1 MB. Installing binaryen lets you drop `--no-opt` for a smaller build.
- The bundled sensitive-word list, lexicon, and documents are demo data; replace them with compliant data sources before real use.

---

## 📚 Data Sources & Licenses

See [`public/data/ATTRIBUTION.md`](public/data/ATTRIBUTION.md) for details.

- Standard lexicon: derived from [jieba](https://github.com/fxsjy/jieba) `dict.txt` (MIT).
- Bigram counts: derived from [Tatoeba](https://tatoeba.org/) Chinese sentences (CC BY 2.0 FR).
- `lede` 0.5.1 is used as an unmodified crate dependency under Apache-2.0; see [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) and [`LICENSES/Apache-2.0.txt`](LICENSES/Apache-2.0.txt).
- Project source code is licensed under the [MIT License](LICENSE).

---

## 🗺️ Roadmap

**v0.1.x — engineering preview (current)**
- Rust/WASM core with five text capabilities, typed TypeScript wrapper, interactive demo, Rust unit tests, data checks, and Playwright E2E

**Candidate next steps**
- Configurable thresholds and candidate scoring weights
- Web Worker offload for large dictionaries and long documents
- Additional language presets and domain corpus tooling
- Import/export helpers for custom dictionaries and sensitive-word sets

---

## 🤝 Contributing

Contributions, issues, and feature ideas are welcome!

- **Report bugs / propose ideas**: [GitHub Issues](https://github.com/doiito/nlp_wasm/issues)
- **Submit PRs**: fork → feature branch → PR against `main`

```bash
git checkout -b feat/my-feature
# make your changes
cargo fmt --check
cargo clippy --all-targets -- -D warnings
npm test
```

---

<div align="center">

Star ⭐ if you find TextGuard useful — local-first text tooling for the browser.

[![GitHub stars](https://img.shields.io/github/stars/doiito/nlp_wasm.svg?style=social&label=Star)](https://github.com/doiito/nlp_wasm)

</div>
