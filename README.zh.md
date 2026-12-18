# 文本守卫 · TextGuard
<div align="center">

**基于 Rust + WebAssembly 的本地优先中文文本守卫** [![Star on GitHub](https://img.shields.io/github/stars/doiito/nlp_wasm?style=flat)](https://github.com/doiito/nlp_wasm)

*敏感词精确定位 · N-gram 错别字检查 · 模糊搜索 · 相似文本召回 · 抽取式文章摘要*

[![Rust](https://img.shields.io/badge/Rust-1.98-orange.svg)](https://www.rust-lang.org/)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-wasm32-654FF0.svg)](https://webassembly.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.9-blue.svg)](https://www.typescriptlang.org/)
[![Vite](https://img.shields.io/badge/Vite-8-646CFF.svg)](https://vite.dev/)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

---

[**English**](README.md) · [**简体中文**](README.zh.md) · [**日本語**](README.ja.md)

</div>

---

**开发状态（2026-12-18）：** TextGuard 当前为 v0.1.0 工程预览版。内置敏感词、标准词库、二元组模型和文档库均为演示数据，**不得直接用于生产内容审核**。

---

## 什么是 TextGuard？

**TextGuard（文本守卫）** 将五项常用的中文文本处理能力封装进一个用 Rust 编写并编译为 **WebAssembly** 的核心模块：

- **敏感词精确定位**：同时返回字节、字符、行、列四套坐标
- **N-gram 错别字检查**：给出带评分排序的纠错候选
- **模糊搜索**：词首写错也能命中词库
- **相似文本召回**：基于字符 N-gram 余弦相似度
- **抽取式文章摘要**：每个选中句都能回映射到原文位置

全部计算都在浏览器本地完成。Rust/WASM 门面只接收纯字符串，数据加载完全由你的 JavaScript 应用控制：可以从自己的服务器下载词库、导入本地文件，或直接使用内置默认数据，文本无需上传到任何服务端。

> *“五项文本能力，一个 WASM 模块，文本不离开浏览器。”*

### 核心架构

| 层级 | 技术 | 职责 |
|------|------|------|
| **敏感词匹配** | `daachorse` 双数组 Aho-Corasick | 多模式精确匹配与重叠命中处理 |
| **分词** | `jieba-rs` + 自定义词典 | 中文分词与自定义词感知 |
| **错别字模型** | 字二元组语料模型 + 词库候选 | 低频二元组检测与编辑距离 1 的候选建议 |
| **模糊搜索** | 字符倒排索引 + Dice + Levenshtein | 容忍拼写错误的词库检索 |
| **相似文本召回** | 字符 N-gram 余弦相似度 | 面向短文本的文档召回 |
| **文章摘要** | `lede` 0.5.1 + jieba 伪词映射 | 确定性抽取式摘要与字数预算选句 |
| **位置映射** | `TextIndex` | UTF-8 字节、Unicode 字符、1-based 行列坐标 |
| **WASM 边界** | `wasm-bindgen` + `serde-wasm-bindgen` | 类型化 TS 封装，返回普通 JS 对象 |
| **演示与测试** | Vite + TypeScript + Playwright | 交互式演示页面与浏览器端到端测试 |

---

## 🔧 亮点速览

### 1. 四套坐标的敏感词精确定位
`DoubleArrayAhoCorasick<u32>` 一次扫描返回**全部重叠命中**。每个命中都带 UTF-8 字节区间、Unicode 字符偏移、1-based 行列号，以及分类、风险等级（1–3）和备注。`detectSensitiveUnique()` 提供「最左最长」不重叠去重结果，适合界面高亮。

### 2. 不误伤正常搭配的 N-gram 错别字检查
检查器用 `jieba-rs` 分词，既检查未知的多字汉字 token，也检查相邻两个单字 token 组成的窗口。只有当窗口内出现语料中低频/未见的相邻二元组，**并且**词库中存在同长度、编辑距离为 1（替换或相邻换位）、能覆盖可疑位置的候选词时才报告。候选按词频、首尾字保持、内部二元组和上下文二元组打分，返回 Top 5。像 `这是`、`很好` 这样的正常搭配不会被误判。

### 3. 词首写错也能命中的模糊搜索
词频 ≥ 50 且长度 ≥ 2 的词库词条，按去重后的单字建立 `daachorse` 字符倒排索引。查询时任意一个字命中即可召回候选——即使第一个字写错——再用 Levenshtein 距离与 Sørensen–Dice 字符 N-gram 相似度复排。结果包含分数、词频与编辑距离。

### 4. 面向短文本的相似召回
文档标题与正文会被归一化为汉字和小写 ASCII 字母数字，并转换为字符 N-gram 词频向量。查询按余弦相似度排序，返回 id、标题、正文、标签和相似度分数。

### 5. 基于 `lede` 的中英文抽取式文章摘要
`lede` 0.5.1 提供确定性的 TF-IDF / 位置 / 长度综合评分与按字符预算选句。中文路径先用 jieba 分句切词，过滤停用词，再把内容词按首次出现顺序映射成小写拉丁伪词后打分；英文直接使用 `lede` 原生分句与评分。每个选中句都**保留原文**并带 `byte/char/line/column` 原文位置，最终按原序拼接。摘要是确定性的，支持 `auto` / `zh` / `en` 语言选择，目标字数夹在 20–20000 之间（默认 240）；当预算小到放不下一整句时，会截断最高分句并标记 `truncated`。

### 6. 运行时数据加载与自定义词典
所有数据都可以在运行时替换或追加：

- `loadLexicon` / `addLexicon`：立即重建 jieba 分词、纠错候选与模糊索引。
- `loadSensitiveJsonl` / `addSensitiveJsonl`：替换或合并敏感词。
- `loadBigrams`：替换二元组语言模型。
- `loadDocumentsJsonl`：替换相似文本召回的文档库。

TypeScript 封装额外提供 URL 加载（`loadFromUrls`、`addLexiconFromUrl`、`addSensitiveFromUrl`）、`File.text()` 导入辅助和完整类型定义。追加自定义词库会即时影响分词、纠错候选、模糊搜索和中文摘要。

### 7. 开箱即用，离线友好
默认数据在编译期嵌入 WASM 模块（`lexicon.txt`：20000 词、`bigram_counts.txt`：41725 个二元组、30 条示例敏感词、10 篇示例文档），因此不发起网络请求也能直接 `new TextGuard()` 使用。演示页面随后通过 JavaScript 从 `/data/` 替换为服务端数据，也支持追加示例自定义词库和导入本地文件。

### 8. 可审计坐标、安全 Rust、无后端
`TextIndex` 预计算字符与行起始偏移，在跨行 UTF-8 文本中实现 O(log n) 坐标映射。所有结果通过 `serde-wasm-bindgen` 的 `json_compatible` 模式序列化为普通 JS 对象（无 `BigInt`）。核心 crate 禁止不安全代码（`unsafe_code = "forbid"`）、拒绝未使用的 `must_use` 结果，并开启 Clippy 检查。

---

## 🚀 快速开始

### 环境要求

- Rust `1.98.1`，含 `wasm32-unknown-unknown` target（由 `rust-toolchain.toml` 固定）
- `wasm-pack`
- Node.js 22+
- Python 3（用于可选的数据完整性校验脚本）

### 运行演示

```bash
git clone https://github.com/doiito/nlp_wasm.git
cd nlp_wasm
npm install
npm run dev          # 先用 wasm-pack 构建 WASM，再启动 Vite（localhost:5178）
```

其他命令：

```bash
npm run build        # WASM + TypeScript 类型检查 + 生产构建，输出到 dist/
npm run preview      # 预览生产构建（localhost）
npm run typecheck    # 仅 TypeScript 类型检查
```

### 离线 / 镜像构建

仓库内的 `.cargo/config.toml` 将 crates.io 指向 `rsproxy` 稀疏索引镜像。首次 `cargo fetch` 之后即可离线构建：

```bash
cargo test --offline
CARGO_NET_OFFLINE=true npm run build:wasm
```

如果你的网络环境更适合直连 crates.io，可以删除或替换该镜像配置。

---

## 🧩 使用方式

```ts
import { TextGuardClient } from './src/index';

const guard = await TextGuardClient.create();
const data = (name: string) => new URL(`data/${name}`, document.baseURI).href;

await guard.loadFromUrls({
  lexicon: data('lexicon.txt'),                       // 替换词库
  sensitive: data('sensitive_words.jsonl'),           // 替换敏感词
  bigrams: data('bigram_counts.txt'),                 // 替换 N-gram 模型
  documents: data('documents.jsonl'),                 // 替换文档库
  customLexicon: data('lexicon.custom.example.txt'),  // 追加自定义词
});

guard.detectSensitiveUnique('请加微信，扫码领取福利');
guard.checkSpelling('我门去公园散步，请测式一下');
guard.fuzzySearch('测式', 8);
guard.similarText('Rust WebAssembly 浏览器本地运行', 5);
guard.segment('我们去公园散步');

const summary = guard.summarizeArticle(articleText, { maxChars: 240, language: 'auto' });
console.log(summary.summary);
for (const sentence of summary.selected) {
  // 行列从 1 开始；char/byte 为半开区间。
  console.log(sentence.span.line, sentence.span.column, sentence.text);
}
```

也可以读取 `<input type="file">` 的 `File.text()` 后调用 `addLexiconFromText`、`addSensitiveFromText` 或 `loadDocumentsFromText`。

### WASM 门面 API

| 方法 | 说明 |
| --- | --- |
| `detectSensitive(text)` | 所有重叠敏感词命中 |
| `detectSensitiveUnique(text)` | 最左最长、不重叠命中（用于高亮） |
| `checkSpelling(text)` | 错别字问题及最多 5 个排序候选 |
| `fuzzySearch(query, limit)` | 容忍拼写错误的词库模糊搜索 |
| `similarText(query, limit)` | 相似文档召回 |
| `segment(text)` | jieba 分词及 byte/char 偏移 |
| `loadLexicon(source)` / `addLexicon(source)` | 替换 / 追加词库 |
| `loadSensitiveJsonl(source)` / `addSensitiveJsonl(source)` | 替换 / 追加敏感词 |
| `loadBigrams(source)` | 替换二元组模型 |
| `loadDocumentsJsonl(source)` | 替换文档库 |
| `summarizeArticle(text, maxChars, language)` | 抽取式摘要；`selected[]` 带原文位置 |
| `stats()` | 当前数据规模 |
| `version()` | TextGuard 组件版本 |
| `ledeVersion()` | 内置 `lede` 版本 |

`TextGuardClient` 以 TypeScript 类型、惰性 WASM 初始化、URL 加载器与 `dispose()` 封装上述方法。所有结果通过 `serde-wasm-bindgen` 的 `json_compatible` 模式序列化，不含 `BigInt`。

### 数据格式

| 数据 | 格式 |
| --- | --- |
| 标准 / 自定义词库 | 每行 `词<TAB>词频`；也接受空格或裸词（词频默认 1）；`#` 开头为注释 |
| 敏感词 | JSONL：`{"word":"加微信","category":"广告导流","level":2,"note":"站外引流"}`；也接受每行一个词 |
| 文档库 | JSONL：`{"id":1,"title":"...","text":"...","tags":["..."]}` |
| N-gram 模型 | 每行 `二元组<TAB>频次`（两个汉字，频次 ≥ 3） |

---

## 📁 目录结构

```text
nlp_wasm/
├─ crates/textguard-core/
│  ├─ src/
│  │  ├─ data.rs        # JSONL / 词库 / 二元组解析 + 内置默认数据
│  │  ├─ index.rs       # byte ↔ char ↔ line/column 映射
│  │  ├─ ngram.rs       # 汉字判定、字符 N-gram、Levenshtein、Dice
│  │  ├─ sensitive.rs   # daachorse Aho-Corasick 敏感词匹配
│  │  ├─ sentence.rs    # 中英文分句及原文位置
│  │  ├─ spell.rs       # jieba-rs 分词 + 二元组错别字检查
│  │  ├─ summary.rs     # lede 打分、预算选句、抽取式摘要
│  │  ├─ fuzzy.rs       # 模糊搜索 + 相似文本余弦召回
│  │  ├─ model.rs       # 可序列化结果类型
│  │  ├─ error.rs       # 带类型的错误
│  │  └─ lib.rs         # wasm-bindgen 门面
│  └─ pkg/              # wasm-pack 产物（gitignore）
├─ public/data/         # 浏览器演示运行时获取的数据
│  ├─ lexicon.txt               # word<TAB>freq
│  ├─ bigram_counts.txt         # 二元组<TAB>频次（count >= 3）
│  ├─ sensitive_words.jsonl
│  ├─ documents.jsonl
│  ├─ lexicon.custom.example.txt
│  └─ ATTRIBUTION.md
├─ src/index.ts         # TS 封装：惰性初始化 + 类型 + URL 加载器
├─ demo/                # 演示页面逻辑与样式
├─ scripts/verify_data.py
├─ tests/browser/       # Playwright E2E
├─ THIRD_PARTY_NOTICES.md
├─ LICENSES/Apache-2.0.txt
├─ LICENSE
└─ index.html
```

---

## 🧪 测试

```bash
npm run test:rust      # 41 个 Rust 单元测试
npm run verify:data    # 数据文件与规模校验
npm run test:e2e       # WASM 构建 + 类型检查 + Vite 构建 + Playwright E2E
```

当前基线：

- `cargo test --offline`：**41 项通过**
- `python3 scripts/verify_data.py`：**20000 词 / 41725 二元组 / 30 条敏感词 / 10 篇文档 / 19 个自定义词，全部校验通过**
- Playwright 浏览器端到端测试：**3 项通过**

E2E 覆盖：服务端数据加载、敏感词行列定位、三类错别字（`我门`、`测式`、`需耍`）、模糊搜索、相似文本召回、jieba 分词、自定义词库合并与文件导入、中英文文章摘要及原文位置展示。若本机 Playwright 自带的 Chromium 不兼容，可在运行 E2E 前通过环境变量 `PLAYWRIGHT_CHROMIUM_PATH` 指定 Chromium 可执行文件。

---

## ⚠️ 已知边界

- 纠错候选是启发式排序，不保证 Top-1 命中；界面展示 Top-5，建议按“优先保留首字 + 词频”理解。
- 内置二元组模型来自有限的 Tatoeba 中文句子语料（CC BY 2.0 FR）。生产环境建议按领域语料重新生成 `bigram_counts.txt`，再通过 `loadBigrams` 替换。
- 摘要是**抽取式**而非生成式：摘要句子直接来自原文，不做改写。中文分句使用启发式规则，专业缩写或特殊排版可能需要按领域调整。
- 中文摘要质量依赖 jieba 词典；专业领域建议通过 `addLexicon` 追加自定义词条。
- 目标字数小到放不下一整句时，会截断得分最高的句子并标记 `truncated: true`。
- 默认 `wasm-pack --no-opt` 产物约 2.5 MB（gzip 约 0.95 MB）；其中 `lede + regex` 约增加 1 MB。安装 binaryen 后可去掉 `--no-opt` 以减小体积。
- 内置敏感词库、词库与文档均为演示数据，正式使用前请替换为合规数据源。

---

## 📚 数据来源与许可

详见 [`public/data/ATTRIBUTION.md`](public/data/ATTRIBUTION.md)。

- 标准词库：由 [jieba](https://github.com/fxsjy/jieba) 的 `dict.txt` 生成（MIT）。
- 二元组统计：由 [Tatoeba](https://tatoeba.org/) 中文句子语料统计（CC BY 2.0 FR）。
- `lede` 0.5.1 以 Apache-2.0 许可作为未修改的 crate 依赖使用；声明见 [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)，许可全文见 [`LICENSES/Apache-2.0.txt`](LICENSES/Apache-2.0.txt)。
- 项目源代码采用 [MIT License](LICENSE)。

---

## 🗺️ 路线图

**v0.1.x — 工程预览版（当前）**
- 五项文本能力的 Rust/WASM 核心、类型化 TypeScript 封装、交互式演示、Rust 单元测试、数据校验与 Playwright E2E

**候选方向**
- 可配置的阈值与候选打分权重
- 使用 Web Worker 卸载大词库与长文档计算
- 更多语言预设与领域语料构建工具
- 自定义词典与敏感词集的导入 / 导出辅助工具

---

## 🤝 参与贡献

欢迎提交问题、功能建议与 PR！

- **报告问题 / 提出想法**：[GitHub Issues](https://github.com/doiito/nlp_wasm/issues)
- **提交 PR**：Fork → 功能分支 → 向 `main` 提交 PR

```bash
git checkout -b feat/my-feature
# 修改代码
cargo fmt --check
cargo clippy --all-targets -- -D warnings
npm test
```

---

<div align="center">

如果 TextGuard 对你有帮助，欢迎点个 Star ⭐ —— 面向浏览器的本地优先文本工具集。

[![GitHub stars](https://img.shields.io/github/stars/doiito/nlp_wasm.svg?style=social&label=Star)](https://github.com/doiito/nlp_wasm)

</div>
