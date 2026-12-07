# Velo v0.14.0 本地正式包验证

2026-12-07（北京时间）。项目所有者要求生成 v0.14.0 正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包，没有创建远程标签或上传附件。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。在干净的发布提交 `4f5fc7987f2ec9ebad7cfdd8eceb66569dc4901b` 上运行：

```text
./scripts/verify-rust.ps1 -Renderer All -Product -SmokeTest
./scripts/package-rust-release.ps1 -OutputDirectory target/release-0.14.0 -Makensis "C:/Program Files (x86)/NSIS/makensis.exe"
```

两个渲染器均通过产品身份构建、格式、Clippy、Rust 测试、数据契约、原生检查、Release 构建和桌面窗口/输入冒烟。正式包使用锁定的 NSIS 3.13 生成；发布清单与 `SHA256SUMS.txt` 已由 `check-release-assets.ps1` 校验。

## 正式资产

位于 `target/release-0.14.0/assets`：

- Software 安装包：`velo-rust-x64-installer.exe`，SHA-256 `4470234F22040CBA9F1CF3D8485977235D917C1E9CAB6656E60AE3128CFBA481`
- FemtoVG / OpenGL 安装包：`velo-rust-femtovg-x64-installer.exe`，SHA-256 `69603F4DCEB6D9F1AC22636EA9894C8E423686010EE21D27A25A5C9329A1A617`
- Software 免安装 ZIP：`velo-rust-x64-portable.zip`，SHA-256 `95B78E6DDC809B0A86F333B16AA0536CDAA3643B21453F6E869F443CF8669D71`
- `velo-launcher-amd64-installer.exe` 与 Software 安装包内容相同，供旧更新器使用。
- 发行清单：`release-manifest.json`；完整校验：`SHA256SUMS.txt`。

免安装 ZIP 已在含中文和空格的目录解压运行，`Velo.exe --version` 返回 `0.14.0`，`--smoke-test` 通过。安装器已编译并记录身份，但本轮没有执行系统级安装事务；安装包未签名。

[用户指南](../../user-guide.md) · [v0.14.0 版本说明](../../releases/0.14.0.md)
