# Velo v0.14.5 本地正式包验证

2026-12-09（北京时间）。项目所有者要求生成 v0.14.5 本地正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包，没有创建远程标签或上传附件。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。在干净的发布提交 `9a05530` 上分别运行：

```text
./scripts/verify-rust.ps1 -Renderer software -Product -SmokeTest
./scripts/verify-rust.ps1 -Renderer femtovg -Product -SmokeTest
./scripts/package-rust-release.ps1 -OutputDirectory target/release-0.14.5 -Makensis "C:/Program Files (x86)/NSIS/makensis.exe"
```

两个渲染器均通过产品身份构建、格式、Clippy、Rust 测试、数据契约、原生检查、Release 构建和桌面窗口/输入冒烟。呼出时窗口会跟随鼠标所在的虚拟桌面，并在鼠标所在的显示器居中，不再固定在主屏；沿用 v0.14.4 的外观合并常规、图钉图标、隐藏后回主页等改动。正式包使用锁定 NSIS 3.13 生成；`check-release-assets.ps1` 已校验发布清单与校验和。

## 正式资产

位于 `target/release-0.14.5/assets`：

- Software 安装包：`velo-rust-x64-installer.exe`，SHA-256 `88d28ed2c9e6f2ab743ffdbbb453f76e551f8b4ba72b5ae392e4b832947ce2a0`
- FemtoVG / OpenGL 安装包：`velo-rust-femtovg-x64-installer.exe`，SHA-256 `f99cf2b29b6acc721423b15497a2452327e6603e21828ef701ccd9a8818ad5d7`
- Software 免安装 ZIP：`velo-rust-x64-portable.zip`，SHA-256 `947e4f02c0d70965e044a2e447b8b32be6a37a2fcb16557b293b199837a5f5c9`
- `velo-launcher-amd64-installer.exe` 与 Software 安装包内容相同，供旧更新器使用。
- 发行清单：`release-manifest.json`；完整校验：`SHA256SUMS.txt`。

免安装 ZIP 已在含中文和空格的目录解压运行，`--smoke-test` 通过。安装器已编译并记录身份，但本轮没有执行系统级安装事务；安装包未签名。

[用户指南](../../user-guide.md) · [v0.14.5 版本说明](../../releases/0.14.5.md)
