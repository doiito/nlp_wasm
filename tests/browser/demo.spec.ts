import { Buffer } from 'node:buffer';
import { expect, test } from '@playwright/test';

test('loads server data and runs every tool', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByTestId('data-status')).toContainText('已从服务器加载', { timeout: 60000 });
  await expect(page.getByTestId('stat-lexicon')).toHaveText('20000');
  await expect(page.getByTestId('stat-bigrams')).not.toHaveText('0');

  await page.getByTestId('sensitive-input').fill('请加微信，扫码领取福利，身份证号发我');
  await page.getByTestId('detect-sensitive').click();
  await expect(page.getByTestId('sensitive-summary')).toContainText('命中');
  await expect(page.getByTestId('sensitive-list')).toContainText('加微信');
  await expect(page.getByTestId('sensitive-list')).toContainText('第 1 行第 2 列');

  await page.getByTestId('spell-input').fill('我门去公园散步，请测式一下，需耍确认。');
  await page.getByTestId('check-spelling').click();
  await expect(page.getByTestId('spell-list')).toContainText('我门');
  await expect(page.getByTestId('spell-list')).toContainText('我们');
  await expect(page.getByTestId('spell-list')).toContainText('测试');
  await expect(page.getByTestId('spell-list')).toContainText('需要');

  await page.getByTestId('fuzzy-input').fill('测式');
  await page.getByTestId('fuzzy-search').click();
  await expect(page.getByTestId('fuzzy-list')).toContainText('测试');

  await page.getByTestId('similar-input').fill('Rust WebAssembly 浏览器本地运行');
  await page.getByTestId('similar-search').click();
  await expect(page.getByTestId('similar-list')).toContainText('技术架构');

  await page.getByTestId('segment-input').fill('我们去公园散步');
  await page.getByTestId('segment-run').click();
  await expect(page.getByTestId('segment-list')).toContainText('我们');
});

test('merges custom dictionary and custom sensitive words from JS', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByTestId('data-status')).toContainText('已从服务器加载', { timeout: 60000 });

  const before = await page.getByTestId('stat-lexicon').textContent();
  await page.getByTestId('load-custom').click();
  await expect
    .poll(async () => Number(await page.getByTestId('stat-lexicon').textContent()))
    .toBeGreaterThan(Number(before));

  await page.getByTestId('fuzzy-input').fill('文本守位');
  await page.getByTestId('fuzzy-search').click();
  await expect(page.getByTestId('fuzzy-list')).toContainText('文本守卫');

  await page.getByTestId('segment-input').fill('文本守卫支持自定义词典');
  await page.getByTestId('segment-run').click();
  await expect(page.getByTestId('segment-list')).toContainText('文本守卫');

  await page.getByTestId('sensitive-file').setInputFiles({
    name: 'custom-sensitive.jsonl',
    mimeType: 'application/jsonl',
    buffer: Buffer.from('{"word":"内部机密","category":"自定义","level":3,"note":"测试"}\n', 'utf8'),
  });
  await expect(page.getByTestId('stat-sensitive')).toHaveText('31');

  await page.getByTestId('sensitive-input').fill('这是内部机密文件');
  await page.getByTestId('detect-sensitive').click();
  await expect(page.getByTestId('sensitive-list')).toContainText('内部机密');
});

const CHINESE_ARTICLE = [
  '人工智能正在改变内容生产。大模型可以快速生成文章、摘要和问答，但也会产生事实错误。',
  '企业需要在效率与可靠性之间取得平衡。检索增强生成把外部知识注入模型，可以降低幻觉。',
  '与此同时，本地化推理成为趋势。小型模型在浏览器中运行，减少数据外传，也降低延迟。',
  '文本守卫把敏感词定位、错别字检查和摘要抽取放在同一个 WebAssembly 模块里。',
].join('\n\n');

const ENGLISH_ARTICLE = [
  'Apollo 11 landed humans on the Moon for the first time.',
  'NASA launched the Saturn V rocket in 1969.',
  'Armstrong and Aldrin walked on the lunar surface.',
  'The mission returned safely to Earth after eight days.',
].join(' ');

test('summarizes articles with source positions', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByTestId('data-status')).toContainText('已从服务器加载', { timeout: 60000 });

  await page.getByTestId('summary-input').fill(CHINESE_ARTICLE);
  await page.getByTestId('summary-length').fill('160');
  await page.getByTestId('summarize').click();

  await expect(page.getByTestId('summary-output')).not.toBeEmpty();
  await expect(page.getByTestId('summary-meta')).toContainText('lede 0.5.1');
  await expect(page.getByTestId('summary-meta')).toContainText('zh');
  await expect(page.getByTestId('summary-list')).toContainText('候选句 #1');
  await expect(page.getByTestId('summary-list')).toContainText('char[');
  await expect(page.getByTestId('summary-list')).toContainText('行第');

  const summary = await page.getByTestId('summary-output').textContent();
  expect(Array.from(summary ?? '').length).toBeLessThanOrEqual(160);

  await page.getByTestId('summary-length').fill('0');
  await page.getByTestId('summarize').click();
  await expect(page.getByTestId('summary-meta')).toContainText('/20 字');

  await page.getByTestId('summary-length').fill('160');
  await page.getByTestId('summary-language').selectOption('en');
  await page.getByTestId('summary-input').fill(ENGLISH_ARTICLE);
  await page.getByTestId('summarize').click();
  await expect(page.getByTestId('summary-meta')).toContainText('en');
  await expect(page.getByTestId('summary-output')).not.toBeEmpty();
});
