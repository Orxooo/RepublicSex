# RepublicSex 文档

> **不支持中国大陆网络直连。** [查看 macOS、Windows、iOS 和 Android 的下载与安装说明](../README.md#下载与安装)。

| 你想做什么 | 从哪里开始 |
| --- | --- |
| 构建 Mac、Windows、未签名 iOS 版及 Android APK，运行本地测试 | [开发与测试](development.md) |
| 查找卡顿、黑屏、切集或加载失败的原因 | [播放诊断](playback-diagnostics.md) |
| 用本地样片手动复现点击、拖动和暂停问题 | [进度条复测](playback-seek.md) |
| 了解会话保存、线路切换、严格安全模式和日志隐私 | [安全与本地数据](security.md) |
| 查看可选的 Mihomo 和 sing-box 分流示例 | [网络分流规则](rules/README.md) |
| 了解代码来源、署名与许可证 | [项目来源](upstreams.md) |
| 查阅旧版本的排查数据与审查结论 | [历史工程记录](archive/README.md) |

## 从界面定位到代码

- **首页与小窗** [Home.tsx](../app/src/pages/Home.tsx) 管理推荐、最新、随机和观看历史筛选。[App.tsx](../app/src/App.tsx) 决定切页后播放器是否继续显示。[Feed.tsx](../app/src/components/Feed.tsx) 负责选集、续播和小窗切换。
- **片单与榜单** [Category.tsx](../app/src/pages/Category.tsx) 和 [Search.tsx](../app/src/pages/Search.tsx) 调用 [前端接口](../app/src/api.ts)。[Rust 命令](../app/src-tauri/src/api.rs) 负责读写数据，[catalog.rs](../app/src-tauri/src/catalog.rs) 提取公开页面的上新、原创、专题、题材和热播榜。
- **播放与网络** [playback.rs](../app/src-tauri/src/playback.rs) 获取对应剧集的播放地址，[media.rs](../app/src-tauri/src/media.rs) 处理封面、清单和分片，[VideoSurface.tsx](../app/src/components/VideoSurface.tsx) 负责播放与解码恢复。网络超时和重试策略位于 [net.rs](../app/src-tauri/src/net.rs)。
