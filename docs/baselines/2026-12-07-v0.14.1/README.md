# Velo v0.14.1 本地正式包验证

2026-12-07（北京时间）。项目所有者要求生成 v0.14.1 本地正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包，没有创建远程标签或上传附件。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。在干净的发布提交 `d8ddea9` 上运行：

```text
./scripts/verify-rust.ps1 -Renderer All -Product -SmokeTest
./scripts/package-rust-release.ps1 -OutputDirectory target/release-0.14.1 -Makensis "C:/Program Files (x86)/NSIS/makensis.exe"
```

两个渲染器均通过产品身份构建、格式、Clippy、Rust 测试、数据契约、原生检查、Release 构建和桌面窗口/输入冒烟。设置页改为单页分组布局，移除手动备份、空格启动、最多结果和候选项排列；保留快捷键、主题、登录启动、全屏保护、搜索权重、Everything、索引目录和更新设置。正式包使用锁定 NSIS 3.13 生成；`check-release-assets.ps1` 已校验发布清单与校验和。

## 正式资产

位于 `target/release-0.14.1/assets`：

- Software 安装包：`velo-rust-x64-installer.exe`，SHA-256 `4D9F082F8199C88E26348B94CFE4DB96FBEFC0116E591EEF62FD722E88C6FAAF`
- FemtoVG / OpenGL 安装包：`velo-rust-femtovg-x64-installer.exe`，SHA-256 `7443140850D3652B1C4D086E3ED430FC700FBA269853B34C3BD89C58F98BCCB9`
- Software 免安装 ZIP：`velo-rust-x64-portable.zip`，SHA-256 `FA918B2A6C5F7CD3CD002EB6E28209B317165992235B47A305C58684E3176CA6`
- `velo-launcher-amd64-installer.exe` 与 Software 安装包内容相同，供旧更新器使用。
- 发行清单：`release-manifest.json`；完整校验：`SHA256SUMS.txt`。

免安装 ZIP 已在含中文和空格的目录解压运行，`Velo.exe --version` 返回 `0.14.1`，`--smoke-test` 通过。安装器已编译并记录身份，但本轮没有执行系统级安装事务；安装包未签名。

[用户指南](../../user-guide.md) · [v0.14.1 版本说明](../../releases/0.14.1.md)
