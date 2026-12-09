# Velo v0.14.4 本地正式包验证

2026-12-09（北京时间）。项目所有者要求生成 v0.14.4 本地正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包，没有创建远程标签或上传附件。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。在干净的发布提交 `f60b941` 上分别运行：

```text
./scripts/verify-rust.ps1 -Renderer software -Product -SmokeTest
./scripts/verify-rust.ps1 -Renderer femtovg -Product -SmokeTest
./scripts/package-rust-release.ps1 -OutputDirectory target/release-0.14.4 -Makensis "C:/Program Files (x86)/NSIS/makensis.exe"
```

两个渲染器均通过产品身份构建、格式、Clippy、Rust 测试、数据契约、原生检查、Release 构建和桌面窗口/输入冒烟。设置页左侧分类由五项调整为四项，“外观”合并进“常规”页并使用“跟随系统 / 深色 / 浅色”分段选择器；固定按钮由星标改为图钉样式，“已固定”分组不再显示；关闭窗口后再次打开回到主页。正式包使用锁定 NSIS 3.13 生成；`check-release-assets.ps1` 已校验发布清单与校验和。

## 正式资产

位于 `target/release-0.14.4/assets`：

- Software 安装包：`velo-rust-x64-installer.exe`，SHA-256 `175f432bffdadb01a0e2625ed13c55babba97dac87c9f7b245fc011d32905ba7`
- FemtoVG / OpenGL 安装包：`velo-rust-femtovg-x64-installer.exe`，SHA-256 `1145528ee90d80cb32b7047bc7b80cec0706f2c8ed6e13dded45b998f773faab`
- Software 免安装 ZIP：`velo-rust-x64-portable.zip`，SHA-256 `d462436ae70f3f3a6a4d8d35dfb7342c8d02a1d3368a759ef0b9f17b605cdeba`
- `velo-launcher-amd64-installer.exe` 与 Software 安装包内容相同，供旧更新器使用。
- 发行清单：`release-manifest.json`；完整校验：`SHA256SUMS.txt`。

免安装 ZIP 已在含中文和空格的目录解压运行，`--smoke-test` 通过。安装器已编译并记录身份，但本轮没有执行系统级安装事务；安装包未签名。

[用户指南](../../user-guide.md) · [v0.14.4 版本说明](../../releases/0.14.4.md)
