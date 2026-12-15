# Velo v0.14.6 本地正式包验证

2026-12-09（北京时间）。项目所有者要求生成 v0.14.6 本地正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包，没有创建远程标签或上传附件。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。在干净的发布提交 `5dd1afc` 上分别运行：

```text
./scripts/verify-rust.ps1 -Renderer software -Product -SmokeTest
./scripts/verify-rust.ps1 -Renderer femtovg -Product -SmokeTest
./scripts/package-rust-release.ps1 -OutputDirectory target/release-0.14.6 -Makensis "C:/Program Files (x86)/NSIS/makensis.exe"
```

两个渲染器均通过产品身份构建、格式、Clippy、Rust 测试、数据契约、原生检查、Release 构建和桌面窗口/输入冒烟。退出启动栏时会清空搜索栏文字，下次打开回到主页；沿用 v0.14.5 的多显示器/虚拟桌面跟随以及 v0.14.4 的外观合并常规、图钉图标、隐藏后回主页等改动。正式包使用锁定 NSIS 3.13 生成；`check-release-assets.ps1` 已校验发布清单与校验和。

## 正式资产

位于 `target/release-0.14.6/assets`：

- Software 安装包：`velo-rust-x64-installer.exe`，SHA-256 `05a59de98ba1d2fdbefbea30959f48de76d2a1c4615b31c25239955113556215`
- FemtoVG / OpenGL 安装包：`velo-rust-femtovg-x64-installer.exe`，SHA-256 `2a523079dc84850e5746be4e17cd6f2b774e1e549737526e889135959a2dfa09`
- Software 免安装 ZIP：`velo-rust-x64-portable.zip`，SHA-256 `3e7d11192cd9beaae92e534bfe9644e81806d66c86225c1e4b7bb7cb83020b2a`
- `velo-launcher-amd64-installer.exe` 与 Software 安装包内容相同，供旧更新器使用。
- 发行清单：`release-manifest.json`；完整校验：`SHA256SUMS.txt`。

免安装 ZIP 已在含中文和空格的目录解压运行，`--smoke-test` 通过。安装器已编译并记录身份，但本轮没有执行系统级安装事务；安装包未签名。

[用户指南](../../user-guide.md) · [v0.14.6 版本说明](../../releases/0.14.6.md)
