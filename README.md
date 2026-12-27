<p align="center">
  <img src="app/public/logo.png" width="108" height="108" alt="">
</p>

<h1 align="center">RepublicSex</h1>

<p align="center">
  适用于 macOS、Windows x64、iOS 和 Android 的第三方 HG 播放器。<br>
  <strong>不支持中国大陆网络直连。</strong>
</p>

<p align="center">
  <a href="docs/README.en.md">English</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_universal.dmg">Mac 通用版</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64-setup.exe">Windows 安装版</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64_portable.zip">Windows 便携版</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_build-4_ios_unsigned.ipa">iOS 未签名 IPA</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_arm64-v8a.apk">Android APK</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/latest">更新说明</a> ·
  <a href="app/">源码</a> ·
  <a href="docs/README.md">文档</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/issues/new/choose">反馈问题</a>
</p>

![深色主播放器，右侧为播放列表，底部为悬浮控制条](docs/assets/player.jpg)

**RepublicSex 0.0.4** 使用 Tauri 2、React、TypeScript 和 Rust 开发。四端共用播放器、片库和三段式悬浮播放栏。

第三方内容服务包含成人内容，仅供成年人使用。仓库不托管影片。文档截图使用本地演示素材，片名、评分和观看记录均为示例。

## 播放与切换

在 **iPhone、iPad 和 Android 设备** 上，上下滑动可以切换影片，轻触左下角的按钮播放或暂停。点开「…」可选择 0.5× 至 2× 倍速。轻触画面可隐藏或恢复控制栏。

在 **Mac 和 Windows** 上，拖动时间数字或播放栏空白处可以移动整组控件，双击复位。鼠标静止 2.2 秒后，播放栏会自动淡出。按 <kbd>H</kbd> 可以手动隐藏或恢复。

在桌面端播放首页影片时，打开 **更多播放选项 → 悬浮小窗**，就能打开分类页并继续观看。拖动小窗底栏可以移动它，点击还原图标会回到原来的剧集和播放位置。想把视频放到其他应用上方，可以在同一菜单选择「画中画」（需要系统支持）。

![浅色分类页，右下角的小窗继续播放当前剧集](docs/assets/floating.jpg)

| 想做什么 | 操作 |
| --- | --- |
| 找新剧 | 首页选择「最新」，或进入分类查看原创、专题和最近更新 |
| 换一批内容 | 选择「随机」，打开「未看过」可以过滤本机最近 80 部作品的观看记录 |
| 查看榜单 | 切换热播榜、推荐榜和飙升榜。官网热播页不可用时，会明确标注「备用榜单」 |
| 接着上次看 | 打开「我的片库」，从历史记录或收藏中选择作品，恢复集数和进度 |
| 专心观看 | 影院模式收起片单，保留播放控制。全屏模式进一步隐藏窗口界面 |

### 桌面端键盘操作

| 按键 | 功能 | 按键 | 功能 |
| --- | --- | --- | --- |
| <kbd>Space</kbd> | 播放或暂停 | <kbd>M</kbd> | 开关声音 |
| <kbd>←</kbd> / <kbd>→</kbd> | 后退或前进 5 秒 | <kbd>↑</kbd> / <kbd>↓</kbd> | 上一部或下一部 |
| <kbd>E</kbd> | 打开选集 | <kbd>C</kbd> | 打开评论 |
| <kbd>T</kbd> | 切换影院模式 | <kbd>F</kbd> | 切换全屏 |
| <kbd>/</kbd> | 搜索 | <kbd>Esc</kbd> | 关闭面板或返回 |

## 下载与安装

> **不支持中国大陆网络直连。** 请先确认使用播放器的设备能正常访问黄果官网和视频服务。登录建议选择「固定线路 1」。如果出现证书错误，请先检查设备网络，再输入账号密码。

| 系统 | 下载 | 使用方法 |
| --- | --- | --- |
| macOS · Apple Silicon 或 Intel | [通用版 DMG](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_universal.dmg) | 打开磁盘映像，将 RepublicSex 拖入「应用程序」 |
| Windows x64 | [安装版 EXE](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64-setup.exe) | 运行安装程序，按提示完成安装 |
| Windows x64 | [便携版 ZIP](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64_portable.zip) | 解压后打开 `RepublicSex.exe`，需要 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) |
| iOS / iPadOS 17.1 及以上 | [未签名 IPA · Build 4](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_build-4_ios_unsigned.ipa) | 安装前需自行签名，可在「我的 → 设置 → 关于 RepublicSex」核对构建号 |
| Android 7.0 及以上 · ARM64 | [APK 安装包](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_arm64-v8a.apk) | 下载后打开 APK 安装。建议更新 Android System WebView |

如果已安装 Android 调试版，请先确认是否需要保留本地记录。调试版和发行版签名不同，需要先卸载调试版，卸载会清除应用数据。

Mac 版使用临时签名，尚未经过 Apple 公证。Windows 版未签名。两种 Windows 版本都在当前用户目录保存观看记录。[下载 SHA-256 校验文件](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/SHA256SUMS.txt)

## 在 Mac 上从源码运行

准备好 Xcode 命令行工具、Rust stable、Node.js 22.12 或更新版本和 pnpm 10。

```sh
git clone https://github.com/Orxooo/RepublicSex.git
cd RepublicSex/app
pnpm install --frozen-lockfile
pnpm app:dev
```

构建本地应用请执行 `pnpm app:build --bundles app`。默认输出到 `src-tauri/target/release/bundle/macos/RepublicSex.app`。

iOS 17.1 及以上版本可在 Mac 上运行 `pnpm ios:unsigned` 生成未签名 IPA，安装前需要自行签名。环境准备与各平台构建步骤见[开发与测试](docs/development.md)。在浏览器里运行 `pnpm dev` 可以检查前端测试页，实际播放需要 Tauri 的原生接口。

## 数据与反馈

观看进度、搜索记录和偏好保存在本机。登录后，第三方服务的会话令牌以明文保存在应用数据目录。提交问题时请勿附上 `session.json`、带签名的播放地址或未经检查的完整日志。

- [播放诊断](docs/playback-diagnostics.md) · [安全与本地数据](docs/security.md)
- [文档与源码导航](docs/README.md) · [贡献指南](.github/CONTRIBUTING.md) · [问题反馈](https://github.com/Orxooo/RepublicSex/issues/new/choose)

## 来源与许可

RepublicSex 基于 [Minireel/HGhub](https://github.com/Minireel/HGhub) 的 [Apple 平台增强版](https://github.com/LNPANDY/HGhub-MacOS-iOS-Version) 继续开发。播放与线路切换参考了 [vps1986/hghub-clone](https://github.com/vps1986/hghub-clone)。界面图标来自 [Phosphor Icons](app/src/licenses/phosphor-icons.txt)。

源码采用 [PolyForm Noncommercial 1.0.0](LICENSE)，仅限非商业用途。分发时请附带许可条款或其网址，并保留[原始署名](docs/upstreams.md)。

> Required Notice: Copyright (c) 2026 Orxooo (https://github.com/Orxooo/RepublicSex) — Original contributions to RepublicSex

> Required Notice: Copyright (c) 2026 HGhub contributors (https://github.com/Minireel/HGhub)
