# 安全与本地数据

默认开启「设置 → 网络 → 严格安全模式」。日常使用建议保持开启。若需要报告问题，先阅读[播放诊断](playback-diagnostics.md)，只分享复现所需的脱敏片段。

## 本机保存了什么

为兼容旧版，应用仍使用标识符 `com.hghub.huangguo`。Windows 应用数据目录为 `%APPDATA%\com.hghub.huangguo\`，macOS 应用数据目录为 `~/Library/Application Support/com.hghub.huangguo/`。

| 位置 | 数据与用途 |
| --- | --- |
| `session.json` | 登录站点、令牌和用户资料以明文 JSON 保存。请勿提交或分享该文件。 |
| `line.json` | 上次手动选择的业务线路。 |
| `security.json` | 严格安全模式的持久化偏好。保存失败时继续使用原设置。 |
| `playback-diagnostics.json`、`playback.log`、`playback.previous.log` | 诊断开关及当前、上一份播放日志。关闭开关后保留已有记录。 |
| `debug.log` | 应用异常、接口错误和自检信息。复制前检查其中的地址和错误详情。 |
| WebView 的本地存储 | 外观、音量、收藏、搜索记录和最近 80 部作品的观看进度。 |

「设置 → 本地数据 → 清理缓存」清理 Rust 进程中的媒体缓存。登录和观看历史独立保存。退出账号会清除本地会话，观看记录可在「我的片库」单独清空。

实现见 [session.rs](../app/src-tauri/src/session.rs)、[store.tsx](../app/src/store.tsx) 和 [media.rs](../app/src-tauri/src/media.rs)。

## 账号与线路

业务线路必须是纯 HTTPS 站点地址。严格模式下，密码登录、注册及携带令牌的请求限于两个固定站点 `huangguoai.com` 和 `huangguoai.ai`。从发布页获取的镜像仅用于游客浏览。

- **手动切换**到不同站点时，客户端保存新线路并清除本地登录状态。
- **自动切换**仅用于部分读取请求。遇到疑似线路故障时，客户端先匿名探测当前线路的首页数据接口。探测也失败时，才按顺序尝试后续线路。自动选择不会覆盖手动偏好，原有令牌仍只对原站点生效。
- **公开栏目**通过匿名请求读取网页。使用内置线路时，如果主站没有返回所需内容，客户端会依次尝试两个已收录的游客镜像，再向地址发布页查询其他镜像。请求只读取同一栏目，不携带登录令牌，也不会更改播放线路。详见[栏目读取](../app/src-tauri/src/catalog.rs)。
- **重定向**方面，业务接口仅允许无请求体、无令牌的 GET 跟随 301、302、303。播放地址请求、登录和注册不会跟随重定向。

实现见 [业务命令](../app/src-tauri/src/api.rs)、[线路切换](../app/src-tauri/src/failover.rs)、[请求实现](../app/src-tauri/src/net.rs)。

## 页面与网络

[正文处理](../app/src/html.ts)使用 DOMPurify 在图片和链接改写前后进行清洗。严格模式仅保留必要的 HTML 排版、链接和图片。外链交给系统浏览器处理，主窗口限制导航。[应用配置](../app/src-tauri/tauri.conf.json)中的内容安全策略限制脚本、媒体和网络来源。

[媒体协议](../app/src-tauri/src/lib.rs)处理封面、HLS 清单和分片。严格模式检查请求来源，兼容没有 `Origin` 头的请求及 `Origin: null`。开发环境还允许本机或明确配置的 `TAURI_DEV_HOST` 通过 1420 端口访问。

[网络策略](../app/src-tauri/src/network_policy.rs)只接受不含用户名或密码的 HTTP(S) 地址。严格模式会检查全部 DNS 结果，拒绝普通内网、回环和保留地址，包含此类地址的混合结果也会被拒绝。连接客户端按模式、主机和端口隔离，校验过的地址最多复用 30 秒。媒体请求最多跟随 5 次重定向，逐跳核验，并阻止从 HTTPS 降级到 HTTP。

### 代理和 IPv6

- 为兼容 FakeIP，客户端放行 `198.18.0.0/15`。依赖其他 FakeIP 地址池或 DNS64 合成地址的网络可能无法直连。
- 系统代理及 `HGHUB_PROXY` 可能自行解析或重映射地址。客户端无法确认代理最终连接的地址，请使用可信代理。可选的域名规则见[分流示例](rules/README.md)。

### 兼容模式

关闭严格模式会放宽内网、导航、内容过滤及账号目标站点限制。兼容模式仍会清洗正文并隔离应用内部协议主机。调试兼容问题时避免向未知站点提交凭据。

启动时的优先级依次为命令行参数、环境变量和已保存设置。参数 `--strict`、`--no-strict` 分别启用或关闭严格模式，对应 `HGHUB_STRICT=1`、`HGHUB_STRICT=0`。应用启动后仍可在设置中切换。

复测入口见[开发与测试](development.md)。旧版审查结论及验证记录保存在[历史工程记录](archive/README.md)。
