# Velo v0.14.3 本地正式包验证

2026-12-08（北京时间）。项目所有者要求生成 v0.14.3 本地正式包，但**不发布到 GitHub**；本轮只生成本地安装包和免安装包，没有创建远程标签或上传附件。

## 范围

Windows 11 x64、Rust 1.99.1、Slint 1.18.1、MSVC 14.50.35717、Windows SDK 10.0.26100.0。在干净的发布提交 `847356e` 上运行：

```text
./scripts/verify-rust.ps1 -Renderer All -Product -SmokeTest
./scripts/package-rust-release.ps1 -OutputDirectory target/release-0.14.3 -Makensis "C:/Program Files (x86)/NSIS/makensis.exe"
```

两个渲染器均通过产品身份构建、格式、Clippy、Rust 测试、数据契约、原生检查、Release 构建和桌面窗口/输入冒烟。设置页保留五项左侧分类导航；文件搜索新增 Arke 来源和“关闭 / Everything / Arke”下拉框，通过 Arke v0.12.0+ 的本地命令行 JSON API 查询全盘索引。正式包使用锁定 NSIS 3.13 生成；`check-release-assets.ps1` 已校验发布清单与校验和。

Arke 接通另用本机 Arke `0.12.0` 运行 `live_search_uses_the_running_arke_index` 实测，`README` 查询返回 200 项；运行时探针通过服务层取得同样的搜索结果。该测试依赖用户机器上的 Arke 索引，不作为 CI 必跑项。

## 正式资产

位于 `target/release-0.14.3/assets`：

- Software 安装包：`velo-rust-x64-installer.exe`，SHA-256 `5F9480A6AD51277658E442ACD62699EAE0244B4530272F12B874071D80367CDD`
- FemtoVG / OpenGL 安装包：`velo-rust-femtovg-x64-installer.exe`，SHA-256 `5F141C065ECE782942287A9B4A4C6113E515CBA17AEE81B65F42D3477C005AA2`
- Software 免安装 ZIP：`velo-rust-x64-portable.zip`，SHA-256 `07CD51FD0699FF01B72BD89E25CCFE75358F5E31AB01FF02DB66DA3DE978741C`
- `velo-launcher-amd64-installer.exe` 与 Software 安装包内容相同，供旧更新器使用。
- 发行清单：`release-manifest.json`；完整校验：`SHA256SUMS.txt`。

免安装 ZIP 已在含中文和空格的目录解压运行，`Velo.exe --version` 返回 `0.14.3`，`--smoke-test` 通过。安装器已编译并记录身份，但本轮没有执行系统级安装事务；安装包未签名。

[用户指南](../../user-guide.md) · [v0.14.3 版本说明](../../releases/0.14.3.md)
