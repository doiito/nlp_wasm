import init, { TextGuard, ledeVersion, version } from '../crates/textguard-core/pkg/textguard_core.js';

export interface TextSpan {
  byte_start: number;
  byte_end: number;
  char_start: number;
  char_end: number;
  line: number;
  column: number;
}

export interface SensitiveMatch {
  word: string;
  category: string;
  level: number;
  note: string;
  span: TextSpan;
}

export interface SpellSuggestion {
  word: string;
  freq: number;
  score: number;
}

export interface SpellIssue {
  text: string;
  span: TextSpan;
  broken_bigram: string;
  suggestions: SpellSuggestion[];
}

export interface FuzzyHit {
  word: string;
  score: number;
  freq: number;
  distance: number;
}

export interface SimilarHit {
  id: number;
  title: string;
  text: string;
  tags: string[];
  score: number;
}

export interface TokenInfo {
  word: string;
  byte_start: number;
  byte_end: number;
  char_start: number;
  char_end: number;
}

export interface Stats {
  sensitive_patterns: number;
  lexicon_words: number;
  bigram_entries: number;
  fuzzy_grams: number;
  documents: number;
}

export type SummaryLanguage = 'auto' | 'zh' | 'en';

export interface SummarySentence {
  index: number;
  text: string;
  span: TextSpan;
  score: number;
  truncated: boolean;
}

export interface ArticleSummary {
  summary: string;
  selected: SummarySentence[];
  language: 'zh' | 'en';
  max_chars: number;
  source_chars: number;
  summary_chars: number;
  sentence_count: number;
  selected_count: number;
  engine: string;
}

export interface SummarizeOptions {
  /** 摘要目标字数，默认 240，夹在 20–20000。 */
  maxChars?: number;
  /** 默认 auto；auto 按汉字占比检测。 */
  language?: SummaryLanguage;
}

export interface DataUrls {
  lexicon?: string;
  sensitive?: string;
  documents?: string;
  bigrams?: string;
  customLexicon?: string;
}

export interface LoadReport {
  lexicon: number;
  sensitive: number;
  documents: number;
  bigrams: number;
  custom: number;
}

const wasmUrl = new URL('../crates/textguard-core/pkg/textguard_core_bg.wasm', import.meta.url);
let initialised: Promise<void> | null = null;

async function ensureReady(): Promise<void> {
  if (initialised === null) {
    initialised = init({ module_or_path: wasmUrl }).then(() => undefined);
  }
  await initialised;
}

async function fetchText(url: string): Promise<string> {
  const response = await fetch(url, { cache: 'no-cache' });
  if (!response.ok) {
    throw new Error(`加载失败 ${response.status} ${response.statusText}: ${url}`);
  }
  return response.text();
}

/**
 * 浏览器侧封装：惰性初始化 wasm，并把 Rust 返回的普通对象断言成 TS 类型。
 * 词典/敏感词/文档/N-gram 模型均可由 JS 从服务器下载文本后写入 wasm。
 */
export class TextGuardClient {
  readonly #guard: TextGuard;

  private constructor(guard: TextGuard) {
    this.#guard = guard;
  }

  static async create(): Promise<TextGuardClient> {
    await ensureReady();
    return new TextGuardClient(new TextGuard());
  }

  static version(): string {
    return version();
  }

  static ledeVersion(): string {
    return ledeVersion();
  }

  detectSensitive(text: string): SensitiveMatch[] {
    return this.#guard.detectSensitive(text) as SensitiveMatch[];
  }

  detectSensitiveUnique(text: string): SensitiveMatch[] {
    return this.#guard.detectSensitiveUnique(text) as SensitiveMatch[];
  }

  checkSpelling(text: string): SpellIssue[] {
    return this.#guard.checkSpelling(text) as SpellIssue[];
  }

  fuzzySearch(query: string, limit = 10): FuzzyHit[] {
    return this.#guard.fuzzySearch(query, limit) as FuzzyHit[];
  }

  similarText(query: string, limit = 5): SimilarHit[] {
    return this.#guard.similarText(query, limit) as SimilarHit[];
  }

  segment(text: string): TokenInfo[] {
    return this.#guard.segment(text) as TokenInfo[];
  }

  stats(): Stats {
    return this.#guard.stats() as Stats;
  }

  /**
   * 抽取式文章摘要。`selected[]` 的每一句都带原文位置，
   * 便于业务侧高亮、跳转或二次核对。
   */
  summarizeArticle(text: string, options: SummarizeOptions = {}): ArticleSummary {
    const maxChars = Math.min(20_000, Math.max(20, Math.trunc(options.maxChars ?? 240)));
    return this.#guard.summarizeArticle(
      text,
      maxChars,
      options.language ?? 'auto',
    ) as ArticleSummary;
  }

  loadSensitiveFromText(text: string): number {
    return this.#guard.loadSensitiveJsonl(text);
  }

  addSensitiveFromText(text: string): number {
    return this.#guard.addSensitiveJsonl(text);
  }

  loadLexiconFromText(text: string): number {
    return this.#guard.loadLexicon(text);
  }

  addLexiconFromText(text: string): number {
    return this.#guard.addLexicon(text);
  }

  loadBigramsFromText(text: string): number {
    return this.#guard.loadBigrams(text);
  }

  loadDocumentsFromText(text: string): number {
    return this.#guard.loadDocumentsJsonl(text);
  }

  async addLexiconFromUrl(url: string): Promise<number> {
    return this.addLexiconFromText(await fetchText(url));
  }

  async addSensitiveFromUrl(url: string): Promise<number> {
    return this.addSensitiveFromText(await fetchText(url));
  }

  async loadFromUrls(urls: DataUrls): Promise<LoadReport> {
    const report: LoadReport = { lexicon: 0, sensitive: 0, documents: 0, bigrams: 0, custom: 0 };
    if (urls.sensitive !== undefined) {
      report.sensitive = this.loadSensitiveFromText(await fetchText(urls.sensitive));
    }
    if (urls.lexicon !== undefined) {
      report.lexicon = this.loadLexiconFromText(await fetchText(urls.lexicon));
    }
    if (urls.bigrams !== undefined) {
      report.bigrams = this.loadBigramsFromText(await fetchText(urls.bigrams));
    }
    if (urls.documents !== undefined) {
      report.documents = this.loadDocumentsFromText(await fetchText(urls.documents));
    }
    if (urls.customLexicon !== undefined) {
      report.custom = this.addLexiconFromText(await fetchText(urls.customLexicon));
    }
    return report;
  }

  dispose(): void {
    this.#guard.free();
  }
}

export { ledeVersion, version };
