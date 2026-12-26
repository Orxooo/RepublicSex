# 播放诊断

## 记录一次故障

1. 打开「设置 → 播放诊断 → 播放诊断日志」。开关默认关闭，开启后会在本机保存。若要记录启动过程，请开启后重启应用。
2. 重现一次问题。记下时间、所在页面和操作，例如「拖到 02:09 后画面停止，声音也停止」。如果定位后一直没有响应，至少等 10 秒再结束记录。
3. 返回设置，关闭诊断并点击「复制播放诊断日志」。关闭后已有日志仍会保留。

日志包含时间、进程、页面、视频及剧集编号、线路主机名、缓冲范围等信息。媒体地址会转换成资源编号。**公开反馈时，请删去可识别个人或观看内容的信息，只保留故障附近的必要字段。** 请勿上传整个应用数据目录、会话文件、带签名的链接或原始网络响应。

macOS 可在 `~/Library/Application Support/com.hghub.huangguo/` 找到当前的 `playback.log` 和轮转前的 `playback.previous.log`。单份文件约 2 MiB 时轮转，复制按钮会读取两份日志。应用的 `debug.log` 独立记录异常和接口错误。详见[安全与本地数据](security.md)。

## 根据现象查记录

| 现象 | 先查哪些字段或事件 |
| --- | --- |
| 首页加载失败 | 查看 `api.end` 的操作、线路、HTTP 状态、业务状态和耗时。用 `line.changed`、`line.automatic_changed` 区分手动和自动切换。 |
| 有封面，播放器持续等待 | 查看 `web.source.load`、`web.hls.manifest` 和 `proxy.end`，区分播放源、清单和分片阶段。 |
| 画面停住，按钮仍显示暂停 | 查看 `web.media.error`、`media_error`、`web.hls.error` 和 `web.player.heartbeat`。共用播放器遇到解码错误码 3 时会尝试重建解码器，记录 `web.decode.recover`。随后检查播放时间是否继续前进。 |
| 点击或拖动进度条后停顿 | 按下文的定位事件顺序检查，重点记录 `elapsed_ms`、`buffered`、`seeking` 和 `paused`。 |
| 切页后仍有声音 | 查看 `web.page.suspended`、`web.play.request` 和 `active`。使用悬浮小窗时，原播放器会保持激活。 |
| 地址被拒绝 | 查看 `network.target_failed`、`security.origin_denied` 和 `web.security.csp_violation`。 |

每行是一条 JSON 记录。`ts` 为 UTC 写入时间，`pid` 为进程编号，`seq` 为序号，`strict` 表示当时的安全模式。前端约每 250 毫秒批量写入，分析短间隔事件时优先看 `data.at` 和同一页面内的 `data.mono_ms`。

### 启动和切换影片

从 `process.start` 开始计时。`home.cache_hit` 表示启动时复用了本地片单，后续的首页请求用于更新片单。`playback.address` 记录前台获取播放地址的耗时，`preload.address` 记录预加载请求。支持视频帧回调的设备通过 `web.media.first_frame` 记录首帧提交显示的时间。使用该事件的 `data.at` 可排除日志批量写入的延迟。已知片长的点播视频可以由 hls.js 直接从保存的位置起播，此时无需额外发起定位。续播时核对首帧的 `frame_time`、播放位置和后续心跳。

### 一次定位的事件顺序

通过 `pid`、`data.session`、`data.player` 和 `data.seek` 关联同一次操作。

1. `web.seek.input.down`、`change` 和 `up` 记录按下、预览和松开。拖动时可以有多次预览，松开后只提交一次。取消操作记作 `web.seek.input.cancel`。
2. `web.seek.request` 记录目标时间和来源。`web.seek.assigned` 表示已经设置播放位置，失败则记录 `web.seek.rejected`。
3. `web.media.seeking` 与 `web.media.seeked` 表示媒体元素开始和完成定位。播放中等待首帧恢复的结果为 `web.seek.resumed`，暂停状态下数据就绪的结果为 `web.seek.ready`。
4. 超过 8 秒仍未完成时记录 `web.seek.timeout`。位置未变或被后续操作替代时，分别检查 `web.seek.noop` 和 `web.seek.superseded`。

### 下载耗时和缓冲耗时

根据 `resource` 关联 `proxy.begin`、`proxy.end` 和 `network.end`。相同资源可能多次请求，用 `request` 与 `attempt` 区分每次尝试。Rust 请求媒体时，等待响应头或后续数据的空闲超时为 10 秒。首次获取 HLS 清单时，如果正文长度未知或不超过 64 KiB，收到响应头后 750 毫秒仍未收到正文就会按原有策略重试。首次请求的清单开始传输后，允许连续 3 秒没有新数据。后续尝试恢复 10 秒的空闲超时。整个请求连同重试和重定向最多等待 20 秒。

`proxy.end` 中的 `warm: true` 表示预加载分片。成功时返回 0 字节是正常现象，实际下载量记录在 `network.end`。播放时由 Rust 将完整分片交给播放器。分析上游响应头等待与下载时间时，请比较 `network.end` 中的 `headers_ms` 和 `elapsed_ms`。分析分片入缓冲的时间时，比较 `web.hlsFragLoaded` 与 `web.hlsFragBuffered`。尚无有效计时的字段会记录为 `null`。

`api.begin` 和 `api.end` 只覆盖通过业务请求封装发出的调用。匿名读取单部影片详情时，如果首个成功响应在收到响应头后 3 秒内未返回完整正文，客户端会在原有的请求时限内重试。可通过同一 `request` 的 `attempt`、`headers_ms` 和 `elapsed_ms` 判断是否触发。播放地址请求单独记录为 `playback.address`，可按顺序查看每次尝试的耗时、是否成功和错误类型。结合 `web.source.load` 与 `proxy.end` 可区分播放地址等待和清单下载耗时。

## 用本地样片排查

请在仓库的 `app/` 目录中执行以下命令。

参见[开发与测试](development.md)安装依赖。以下命令使用模拟业务数据和本地 HLS 分片，测试过程会拦截外部访问。

```sh
pnpm test:playback
pnpm test:playback --scenarios seek,decode
```

第一条执行全部场景，第二条只检查定位和解码恢复。

| 场景 | 检查内容 |
| --- | --- |
| `seek` | 共用播放器的点击、拖动、暂停、键盘定位和诊断开关 |
| `resume` | 续播从保存位置开始，首个分片只加载、写入一次 |
| `legacy` | 帖子详情独立播放器的定位操作 |
| `stall` | 延迟分片以验证 8 秒超时记录，恢复后检查首帧 |
| `decode` | 播放中途触发媒体解码错误，确认从中断处继续播放 |
| `lifecycle` | 页面切换、清单延迟、播放器延迟挂载和手动暂停 |
| `mms` | 在 Chromium 中模拟 ManagedMediaSource 的选择与恢复行为 |

默认保存到 `test-results/playback/<UTC 时间>/`。先查看 `report.json`，再查场景目录中的 `playback.jsonl`、`network.jsonl`、`console.jsonl`、`final.png` 或 `trace.zip`。本地媒体服务器单独记录 `media-server.jsonl`。可用 `pnpm exec playwright-core show-trace <trace.zip 路径>` 打开追踪文件。

可通过 `--media-dir DIR` 复用本地 `list.m3u8` 与 `seg*.ts`，通过 `--browser-executable PATH` 选择 Chromium，通过 `--output NEW_DIR` 写入新目录。FFmpeg 路径可用环境变量 `FFMPEG_PATH` 指定。

浏览器测试使用真实 React 控件与 hls.js。要检查 macOS 原生 WebKit、Rust 媒体代理或实际 CDN，请用安装版复现。手动操作样片的步骤见[进度条复测](playback-seek.md)。

实现见 [前端诊断](../app/src/playbackDiagnostics.ts)、[日志处理](../app/src-tauri/src/playback_log.rs) 和 [播放测试](../app/scripts/test-playback.mjs)。
