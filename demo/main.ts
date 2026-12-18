import {
  TextGuardClient,
  type ArticleSummary,
  type FuzzyHit,
  type SensitiveMatch,
  type SimilarHit,
  type SpellIssue,
  type Stats,
  type SummaryLanguage,
  type TokenInfo,
} from '../src/index';

const dataUrl = (name: string): string => new URL(`data/${name}`, document.baseURI).href;

function el<T extends Element>(selector: string): T {
  const node = document.querySelector<T>(selector);
  if (node === null) {
    throw new Error(`缺少元素 ${selector}`);
  }
  return node;
}

function area(selector: string): HTMLTextAreaElement {
  return el<HTMLTextAreaElement>(selector);
}

function field(selector: string): HTMLInputElement {
  return el<HTMLInputElement>(selector);
}

function setText(selector: string, value: string): void {
  el<HTMLElement>(selector).textContent = value;
}

function clear(node: HTMLElement): void {
  node.replaceChildren();
}

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function setStatus(message: string, warn = false): void {
  const status = el<HTMLElement>('#data-status');
  status.textContent = message;
  status.className = warn ? 'data-status warn' : 'data-status ok';
}

function chip(text: string, className = 'chip'): HTMLSpanElement {
  const span = document.createElement('span');
  span.className = className;
  span.textContent = text;
  return span;
}

function renderStats(stats: Stats): void {
  setText('[data-stat="sensitive"]', String(stats.sensitive_patterns));
  setText('[data-stat="lexicon"]', String(stats.lexicon_words));
  setText('[data-stat="bigrams"]', String(stats.bigram_entries));
  setText('[data-stat="fuzzy"]', String(stats.fuzzy_grams));
  setText('[data-stat="documents"]', String(stats.documents));
}

function renderSensitive(matches: SensitiveMatch[], total: number, text: string): void {
  setText(
    '#sensitive-summary',
    `命中 ${matches.length} 处（含重叠共 ${total} 处）`,
  );
  const highlight = el<HTMLElement>('#sensitive-highlight');
  clear(highlight);
  const chars = Array.from(text);
  let cursor = 0;
  for (const match of [...matches].sort((a, b) => a.span.char_start - b.span.char_start)) {
    const start = Math.max(cursor, match.span.char_start);
    const end = Math.max(start, match.span.char_end);
    if (start > cursor) {
      highlight.append(document.createTextNode(chars.slice(cursor, start).join('')));
    }
    const mark = document.createElement('mark');
    mark.className = `level-${match.level}`;
    mark.textContent = chars.slice(start, end).join('');
    mark.title = `${match.category} · 风险等级 ${match.level} · ${match.note}`;
    highlight.append(mark);
    cursor = end;
  }
  if (cursor < chars.length) {
    highlight.append(document.createTextNode(chars.slice(cursor).join('')));
  }

  const list = el<HTMLElement>('#sensitive-list');
  clear(list);
  if (matches.length === 0) {
    list.append(document.createTextNode('未命中敏感词。'));
    return;
  }
  for (const match of matches) {
    const card = document.createElement('article');
    card.className = 'hit-card';
    const head = document.createElement('div');
    head.className = 'hit-head';
    const word = document.createElement('strong');
    word.textContent = match.word;
    const tag = chip(`${match.category} · L${match.level}`, 'tag');
    head.append(word, tag);
    const meta = document.createElement('p');
    meta.className = 'meta';
    meta.textContent = `第 ${match.span.line} 行第 ${match.span.column} 列 · char[${match.span.char_start}, ${match.span.char_end}) · byte[${match.span.byte_start}, ${match.span.byte_end})`;
    card.append(head, meta);
    if (match.note !== '') {
      const note = document.createElement('p');
      note.className = 'note';
      note.textContent = match.note;
      card.append(note);
    }
    list.append(card);
  }
}

function renderSpelling(issues: SpellIssue[]): void {
  setText(
    '#spell-summary',
    issues.length === 0 ? '未发现疑似错别字' : `发现 ${issues.length} 处疑似错别字`,
  );
  const list = el<HTMLElement>('#spell-list');
  clear(list);
  if (issues.length === 0) {
    list.append(document.createTextNode('文本通过二元组语言模型检查。'));
    return;
  }
  for (const issue of issues) {
    const card = document.createElement('article');
    card.className = 'hit-card';
    const head = document.createElement('div');
    head.className = 'hit-head';
    const word = document.createElement('strong');
    word.className = 'issue-word';
    word.textContent = issue.text;
    const meta = document.createElement('span');
    meta.className = 'meta';
    meta.textContent = `第 ${issue.span.line} 行第 ${issue.span.column} 列 · 可疑二元组「${issue.broken_bigram}」`;
    head.append(word, meta);
    const body = document.createElement('div');
    body.className = 'suggestions';
    for (const suggestion of issue.suggestions) {
      const option = chip(suggestion.word, 'chip suggestion');
      const detail = document.createElement('small');
      detail.textContent = `频次 ${suggestion.freq} · 分数 ${suggestion.score.toFixed(2)}`;
      option.append(detail);
      body.append(option);
    }
    if (issue.suggestions.length === 0) {
      body.append(chip('暂无候选', 'chip muted'));
    }
    card.append(head, body);
    list.append(card);
  }
}

function renderFuzzy(hits: FuzzyHit[]): void {
  const list = el<HTMLElement>('#fuzzy-list');
  clear(list);
  if (hits.length === 0) {
    list.append(document.createTextNode('没有匹配词。'));
    return;
  }
  for (const hit of hits) {
    const row = document.createElement('div');
    row.className = 'row';
    const word = document.createElement('strong');
    word.textContent = hit.word;
    const meta = document.createElement('span');
    meta.className = 'meta';
    meta.textContent = `分数 ${hit.score.toFixed(3)} · 词频 ${hit.freq} · 编辑距离 ${hit.distance}`;
    row.append(word, meta);
    list.append(row);
  }
}

function renderSimilar(hits: SimilarHit[]): void {
  const list = el<HTMLElement>('#similar-list');
  clear(list);
  if (hits.length === 0) {
    list.append(document.createTextNode('没有相似文档。'));
    return;
  }
  for (const hit of hits) {
    const card = document.createElement('article');
    card.className = 'hit-card';
    const head = document.createElement('div');
    head.className = 'hit-head';
    const title = document.createElement('strong');
    title.textContent = hit.title;
    const score = chip(`相似度 ${hit.score.toFixed(3)}`, 'tag');
    head.append(title, score);
    const text = document.createElement('p');
    text.className = 'note';
    text.textContent = hit.text.length > 120 ? `${hit.text.slice(0, 120)}…` : hit.text;
    card.append(head, text);
    if (hit.tags.length > 0) {
      const tags = document.createElement('div');
      tags.className = 'suggestions';
      for (const tag of hit.tags) {
        tags.append(chip(tag, 'chip muted'));
      }
      card.append(tags);
    }
    list.append(card);
  }
}

function renderSegments(tokens: TokenInfo[]): void {
  const list = el<HTMLElement>('#segment-list');
  clear(list);
  for (const token of tokens) {
    const item = chip(token.word, 'token');
    const detail = document.createElement('small');
    detail.textContent = `char ${token.char_start}-${token.char_end} · byte ${token.byte_start}-${token.byte_end}`;
    item.append(detail);
    list.append(item);
  }
}

function renderSummary(result: ArticleSummary): void {
  setText(
    '#summary-meta',
    `${result.engine} · ${result.language} · 原文 ${result.source_chars} 字 · 摘要 ${result.summary_chars}/${result.max_chars} 字 · 选中 ${result.selected_count}/${result.sentence_count} 句`,
  );
  const output = el<HTMLElement>('#summary-output');
  output.textContent = result.summary === '' ? '没有可抽取的句子。' : result.summary;

  const list = el<HTMLElement>('#summary-list');
  clear(list);
  for (const item of result.selected) {
    const card = document.createElement('article');
    card.className = 'hit-card';
    const head = document.createElement('div');
    head.className = 'hit-head';
    const title = document.createElement('strong');
    title.textContent = `候选句 #${item.index + 1}`;
    head.append(title, chip(`分数 ${item.score.toFixed(3)}`, 'tag'));
    if (item.truncated) {
      head.append(chip('预算截断', 'chip muted'));
    }
    const meta = document.createElement('p');
    meta.className = 'meta';
    meta.textContent = `第 ${item.span.line} 行第 ${item.span.column} 列 · char[${item.span.char_start}, ${item.span.char_end}) · byte[${item.span.byte_start}, ${item.span.byte_end})`;
    const text = document.createElement('p');
    text.className = 'note';
    text.textContent = item.text;
    card.append(head, meta, text);
    list.append(card);
  }
}

async function loadServer(client: TextGuardClient): Promise<void> {
  setStatus('正在从服务器下载数据…');
  try {
    const report = await client.loadFromUrls({
      lexicon: dataUrl('lexicon.txt'),
      sensitive: dataUrl('sensitive_words.jsonl'),
      bigrams: dataUrl('bigram_counts.txt'),
      documents: dataUrl('documents.jsonl'),
    });
    renderStats(client.stats());
    setStatus(
      `已从服务器加载：词库 ${report.lexicon} · 敏感词 ${report.sensitive} · 二元组 ${report.bigrams} · 文档 ${report.documents}`,
    );
  } catch (error) {
    setStatus(`服务端数据加载失败，已使用内置数据：${describe(error)}`, true);
  }
}

function wireFile(
  client: TextGuardClient,
  selector: string,
  kind: 'lexicon' | 'sensitive' | 'documents',
): void {
  el<HTMLInputElement>(selector).addEventListener('change', async (event) => {
    const target = event.target;
    if (!(target instanceof HTMLInputElement)) {
      return;
    }
    const file = target.files?.[0];
    if (file === undefined) {
      return;
    }
    try {
      const text = await file.text();
      if (kind === 'lexicon') {
        const count = client.addLexiconFromText(text);
        renderStats(client.stats());
        setStatus(`已导入自定义词库 ${file.name}，当前词库 ${count} 条。`);
      } else if (kind === 'sensitive') {
        const count = client.addSensitiveFromText(text);
        renderStats(client.stats());
        setStatus(`已导入敏感词 ${file.name}，当前敏感词 ${count} 条。`);
      } else {
        const count = client.loadDocumentsFromText(text);
        renderStats(client.stats());
        setStatus(`已导入文档库 ${file.name}，当前文档 ${count} 篇。`);
      }
      target.value = '';
    } catch (error) {
      setStatus(`导入失败：${describe(error)}`, true);
    }
  });
}

function wire(client: TextGuardClient): void {
  el<HTMLButtonElement>('#load-server').addEventListener('click', () => {
    void loadServer(client);
  });

  el<HTMLButtonElement>('#load-custom').addEventListener('click', async () => {
    try {
      const count = await client.addLexiconFromUrl(dataUrl('lexicon.custom.example.txt'));
      renderStats(client.stats());
      setStatus(`已从服务器追加示例自定义词库，当前词库 ${count} 条。`);
    } catch (error) {
      setStatus(`追加失败：${describe(error)}`, true);
    }
  });

  wireFile(client, '#lexicon-file', 'lexicon');
  wireFile(client, '#sensitive-file', 'sensitive');
  wireFile(client, '#documents-file', 'documents');

  el<HTMLButtonElement>('#detect-sensitive').addEventListener('click', () => {
    const text = area('#sensitive-input').value;
    renderSensitive(client.detectSensitiveUnique(text), client.detectSensitive(text).length, text);
  });

  el<HTMLButtonElement>('#check-spelling').addEventListener('click', () => {
    renderSpelling(client.checkSpelling(area('#spell-input').value));
  });

  el<HTMLButtonElement>('#fuzzy-search').addEventListener('click', () => {
    const limit = Math.min(50, Math.max(1, Number.parseInt(field('#fuzzy-limit').value, 10) || 8));
    renderFuzzy(client.fuzzySearch(field('#fuzzy-input').value, limit));
  });

  el<HTMLButtonElement>('#similar-search').addEventListener('click', () => {
    renderSimilar(client.similarText(area('#similar-input').value, 5));
  });

  el<HTMLButtonElement>('#segment-run').addEventListener('click', () => {
    renderSegments(client.segment(field('#segment-input').value));
  });

  el<HTMLButtonElement>('#summarize').addEventListener('click', () => {
    const parsedLength = Number.parseInt(field('#summary-length').value, 10);
    const maxChars = Number.isNaN(parsedLength)
      ? 240
      : Math.min(20_000, Math.max(20, parsedLength));
    const language = el<HTMLSelectElement>('#summary-language').value as SummaryLanguage;
    try {
      renderSummary(
        client.summarizeArticle(area('#summary-input').value, { maxChars, language }),
      );
    } catch (error) {
      setText('#summary-meta', `摘要失败：${describe(error)}`);
    }
  });
}

async function main(): Promise<void> {
  const client = await TextGuardClient.create();
  setText('#version', `${TextGuardClient.version()} · lede ${TextGuardClient.ledeVersion()}`);
  renderStats(client.stats());
  wire(client);
  await loadServer(client);
}

void main().catch((error: unknown) => {
  setStatus(`初始化失败：${describe(error)}`, true);
});
