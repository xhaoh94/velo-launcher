# Velo v0.14.0 本地正式包验证

2026-12-07（北京时间）。项目所有者要求生成 v0.14.0 正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。使用 `verify-rust.ps1 -Product -SmokeTest` 对 Software 与 FemtoVG 两个渲染器运行产品身份构建，随后用锁定 NSIS 生成安装包和 Software 免安装 ZIP。

本轮覆盖格式、Clippy、Rust 单测、固化数据契约、原生检查、Release 构建、桌面窗口/输入冒烟、首页分组、文件搜索分页、隐藏/恢复、默认快捷键和配置兼容。未上传 GitHub，也未执行公开发布脚本。

正式资产位于 `target/release-0.14.0/assets`，由 `release-manifest.json` 与 `SHA256SUMS.txt` 绑定。
