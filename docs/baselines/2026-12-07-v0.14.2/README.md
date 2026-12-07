# Velo v0.14.2 本地正式包验证

2026-12-07（北京时间）。项目所有者要求生成 v0.14.2 本地正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包，没有创建远程标签或上传附件。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。在干净的发布提交 `c12b8ab` 上运行：

```text
./scripts/verify-rust.ps1 -Renderer All -Product -SmokeTest
./scripts/package-rust-release.ps1 -OutputDirectory target/release-0.14.2 -Makensis "C:/Program Files (x86)/NSIS/makensis.exe"
```

两个渲染器均通过产品身份构建、格式、Clippy、Rust 测试、数据契约、原生检查、Release 构建和桌面窗口/输入冒烟。设置页改为五项左侧分类导航与聚焦页面，主题改为预览卡片，应用索引改为两栏布局；保留显式保存模型及既有的搜索、索引、Everything 和更新功能。正式包使用锁定 NSIS 3.13 生成；`check-release-assets.ps1` 已校验发布清单与校验和。

## 正式资产

位于 `target/release-0.14.2/assets`：

- Software 安装包：`velo-rust-x64-installer.exe`，SHA-256 `5BDCC973269B8E0265C1AB293276F44D2EAB1BE3DE818A05AC96195AFB40DEFE`
- FemtoVG / OpenGL 安装包：`velo-rust-femtovg-x64-installer.exe`，SHA-256 `67A709EB595AD051A3779F309E7FF931332CA598B84C471488C2EDAFC1F1F4F8`
- Software 免安装 ZIP：`velo-rust-x64-portable.zip`，SHA-256 `A72FA2AAD671333D15D0FD668DCE3FF878958E1756D439060FD0484EA9A6FCFC`
- `velo-launcher-amd64-installer.exe` 与 Software 安装包内容相同，供旧更新器使用。
- 发行清单：`release-manifest.json`；完整校验：`SHA256SUMS.txt`。

免安装 ZIP 已在含中文和空格的目录解压运行，`Velo.exe --version` 返回 `0.14.2`，`--smoke-test` 通过。安装器已编译并记录身份，但本轮没有执行系统级安装事务；安装包未签名。

[用户指南](../../user-guide.md) · [v0.14.2 版本说明](../../releases/0.14.2.md)
