# 数据来源与许可（Data attribution）

本项目是演示/工程样例。随包数据与第三方来源如下，正式对外交付前请按贵司合规要求复核。

| 数据 | 文件 | 来源与许可 |
| --- | --- | --- |
| 标准词库（前 20000 个纯中文高频词） | `public/data/lexicon.txt` | 由 [jieba](https://github.com/fxsjy/jieba) 的 `dict.txt` 词频表按词频筛选生成；jieba 采用 MIT 许可。 |
| N-gram 二元组统计 | `public/data/bigram_counts.txt` | 由 [Tatoeba](https://tatoeba.org/) 中文句子语料（`cmn_sentences`，**CC BY 2.0 FR**）统计相邻汉字二元组词频，仅保留出现 ≥3 次的组合。 |
| 示例敏感词 | `public/data/sensitive_words.jsonl` | 本项目自建示例，仅用于功能演示，**不得用于生产内容审核**。 |
| 示例文档（相似文本召回） | `public/data/documents.jsonl` | 本项目自建示例。 |
| 自定义词典示例 | `public/data/lexicon.custom.example.txt` | 本项目自建示例。 |

## 重新生成步骤（可复现）

```bash
# 1) 标准词库：下载 jieba dict.txt，按“纯中文、长度 1-6、词频降序”取前 20000
# 2) 二元组：下载 Tatoeba cmn_sentences.tsv.bz2，按标点切分为汉字 run，统计相邻二元组，
#    仅保留 count>=3 的汉-汉二元组，输出 pair<TAB>count
```

以上脚本为一次性离线数据构建，不参与运行时；运行时只读取构建后的 `public/data/*.txt` / `*.jsonl`。
