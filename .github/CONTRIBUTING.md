# 参与 RepublicSex

欢迎用中文或英文提交问题和改动。开始前请阅读[项目来源与非商业许可](../docs/upstreams.md)。

## 反馈问题

先搜索[已有问题](https://github.com/Orxooo/RepublicSex/issues)。提交时写明系统版本、芯片、应用版本和复现步骤。播放异常请说明发生在起播、拖动进度、切集还是从小窗还原时。

如需日志，参考[播放诊断](../docs/playback-diagnostics.md)，只提供相关的脱敏片段。请勿上传账号、会话文件、访问令牌、播放直链或含有个人信息的截图。安全问题请勿在公开 Issue 中披露敏感细节。

## 提交代码

1. 按照[开发指南](../docs/development.md)运行项目，从 `main` 创建分支。
2. 每次改动聚焦一个问题。在 PR 中说明用户可见的变化、复现方法和验证环境。
3. 进入 `app/` 目录。前端修改运行 `pnpm build`，网络层或原生命令修改运行 `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib`。调整播放器或目录时，分别运行 `pnpm test:playback` 或 `pnpm test:api-loading`。
4. 界面截图使用演示素材。请区分浏览器、macOS 应用、模拟器和真机上的结果。

## 文件位置

| 目录 | 用途 |
| --- | --- |
| [app/src/pages](../app/src/pages) · [app/src/components](../app/src/components) | 页面、播放器与交互组件 |
| [app/src-tauri/src](../app/src-tauri/src) | 原生命令、目录、媒体代理与会话 |
| [app/assets/branding](../app/assets/branding) · [app/src-tauri/icons](../app/src-tauri/icons) | 品牌源文件与各平台应用图标 |
| [app/tests](../app/tests) · [app/scripts](../app/scripts) | 浏览器测试页、媒体样片服务与回归脚本 |
| [docs](../docs/README.md) · [docs/rules](../docs/rules/README.md) | 使用说明、历史工程记录与可选网络规则 |
