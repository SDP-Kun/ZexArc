# ZexArch / 方寸

免费、开源、界面好看的桌面压缩工具。Windows 首发，核心引擎保持平台无关。

## 状态

早期开发中（P0 基础阶段）。当前只包含 `zex-core` 工作区骨架与基础领域类型。

## 目录

- `crates/zex-core` — 平台无关的核心类型：路径安全校验、条目、错误模型
- `docs/` — 设计文档与实施计划

## 开发

```bash
cargo test -p zex-core
cargo clippy -p zex-core --all-targets -- -D warnings
```

## 许可

MIT OR Apache-2.0
