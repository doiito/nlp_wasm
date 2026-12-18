# 第三方软件声明

## lede 0.5.1

- 项目地址：<https://github.com/yonk-labs/lede>
- 来源：crates.io（`lede = "=0.5.1"`）
- 许可：Apache License 2.0
- 使用方式：作为 Rust crate 依赖编译进 WebAssembly 产物；未修改其源码。
- 许可全文：[`LICENSES/Apache-2.0.txt`](LICENSES/Apache-2.0.txt)

lede 提供确定性的抽取式摘要打分原语（TF-IDF / 位置 / 长度综合评分与字符预算选句）。
中文支持由本项目在调用侧通过 jieba 分词与伪词映射适配。
