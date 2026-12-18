#!/usr/bin/env python3
"""Validate the data files served to the browser demo.

Run: python3 scripts/verify_data.py
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "public" / "data"


def is_han(ch: str) -> bool:
    code = ord(ch)
    return (
        0x3400 <= code <= 0x4DBF
        or 0x4E00 <= code <= 0x9FFF
        or 0xF900 <= code <= 0xFAFF
        or 0x20000 <= code <= 0x2FA1F
    )


def read_lexicon(path: Path) -> dict[str, int]:
    words: dict[str, int] = {}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        word = parts[0]
        freq = int(parts[1]) if len(parts) > 1 else 1
        if word in words:
            raise AssertionError(f"duplicate lexicon word: {word}")
        words[word] = max(1, freq)
    return words


def read_bigrams(path: Path) -> dict[str, int]:
    counts: dict[str, int] = {}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        pair, _, count = line.partition("\t")
        if len(pair) != 2 or not all(is_han(ch) for ch in pair):
            raise AssertionError(f"invalid bigram pair: {pair!r}")
        counts[pair] = int(count)
    return counts


def read_jsonl(path: Path) -> list[dict]:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        rows.append(json.loads(line))
    return rows


def main() -> int:
    failures: list[str] = []
    lexicon = read_lexicon(DATA / "lexicon.txt")
    bigrams = read_bigrams(DATA / "bigram_counts.txt")
    sensitive = read_jsonl(DATA / "sensitive_words.jsonl")
    documents = read_jsonl(DATA / "documents.jsonl")
    custom = read_lexicon(DATA / "lexicon.custom.example.txt")

    if not 15000 <= len(lexicon) <= 30000:
        failures.append(f"lexicon size out of range: {len(lexicon)}")
    for word, freq in lexicon.items():
        if not 1 <= len(word) <= 6:
            failures.append(f"lexicon word length out of range: {word}")
            break
        if not all(is_han(ch) for ch in word):
            failures.append(f"lexicon word is not pure Han: {word}")
            break
        if freq < 1:
            failures.append(f"lexicon freq must be positive: {word}")
            break
    for required in ("我们", "他们", "测试", "需要"):
        if required not in lexicon:
            failures.append(f"lexicon missing required word: {required}")

    if len(bigrams) < 20000:
        failures.append(f"too few bigrams: {len(bigrams)}")
    for pair, count in bigrams.items():
        if count < 3:
            failures.append(f"bigram count below threshold: {pair}={count}")
            break
    for positive in ("这是", "很好", "我在"):
        if bigrams.get(positive, 0) < 100:
            failures.append(f"expected common bigram: {positive}={bigrams.get(positive, 0)}")
    for broken in ("我门", "测式", "需耍", "他门"):
        if bigrams.get(broken, 0) >= 3:
            failures.append(f"typo bigram unexpectedly common: {broken}={bigrams[broken]}")

    if len(sensitive) < 20:
        failures.append(f"too few sensitive words: {len(sensitive)}")
    seen: set[str] = set()
    for row in sensitive:
        word = row.get("word")
        if not isinstance(word, str) or word == "":
            failures.append("sensitive row missing word")
            break
        if word in seen:
            failures.append(f"duplicate sensitive word: {word}")
            break
        seen.add(word)
        if not 1 <= int(row.get("level", 1)) <= 3:
            failures.append(f"sensitive level out of range: {word}")
            break

    if len(documents) < 5:
        failures.append(f"too few documents: {len(documents)}")
    for row in documents:
        if not str(row.get("title", "")).strip() or not str(row.get("text", "")).strip():
            failures.append("document missing title/text")
            break

    if len(custom) < 10:
        failures.append(f"too few custom lexicon words: {len(custom)}")
    if "文本守卫" not in custom:
        failures.append("custom lexicon missing 文本守卫")

    print(f"lexicon      : {len(lexicon)} words")
    print(f"bigrams      : {len(bigrams)} pairs (count >= 3)")
    print(f"sensitive    : {len(sensitive)} rows")
    print(f"documents    : {len(documents)} docs")
    print(f"custom lexicon: {len(custom)} words")
    if failures:
        print("\nVALIDATION FAILED", file=sys.stderr)
        for failure in failures:
            print(f" - {failure}", file=sys.stderr)
        return 1
    print("\nAll data checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
