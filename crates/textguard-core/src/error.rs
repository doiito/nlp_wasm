//! Typed errors for the core library. The wasm facade converts these into
//! `JsValue` strings at the boundary.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TextGuardError {
    #[error("{kind} 第 {line} 行解析失败：{message}")]
    JsonLine {
        kind: &'static str,
        line: usize,
        message: String,
    },
    #[error("Aho-Corasick 自动机构建失败：{0}")]
    Automaton(String),
    #[error("标准词库为空，无法构建 N-gram 模型")]
    EmptyLexicon,
    #[error("jieba-rs 分词器构建失败：{0}")]
    Tokenizer(String),
    #[error("不支持的摘要语言：{0}（可选 auto / zh / en）")]
    UnsupportedLanguage(String),
}
