# 桌面进度条复测

用本机生成的 90 秒 HLS 样片检查进度条在控制栏隐藏、拖动和暂停时的行为。测试页使用实际播放器组件和 hls.js，业务数据和媒体地址由本地测试环境提供。

## 启动样片服务

需要 Python 3、FFmpeg 和[前端开发依赖](development.md)。进入仓库的 `app/` 目录后运行以下命令，保持当前终端开启。

```sh
seek_fixture_dir=$(mktemp -d)
ffmpeg -hide_banner -loglevel error \
  -f lavfi -i testsrc2=size=320x180:rate=15 \
  -f lavfi -i sine=frequency=440:sample_rate=44100 -t 90 \
  -c:v libx264 -preset ultrafast -g 30 -sc_threshold 0 -pix_fmt yuv420p \
  -c:a aac -f hls -hls_time 2 -hls_playlist_type vod \
  -hls_segment_filename "$seek_fixture_dir/seg%03d.ts" "$seek_fixture_dir/list.m3u8"
python3 tests/serve-seek-media.py "$seek_fixture_dir"
```

在另一个终端进入同一目录，执行 `pnpm dev --host 127.0.0.1`。打开[共用播放器](http://127.0.0.1:1420/tests/player-seek.html?diagnostics=1)并等待控制栏隐藏。测试页会检查进度条位置是否仍能接收点击，结果写入 `#results`。另可打开[帖子播放器](http://127.0.0.1:1420/tests/player-seek.html?diagnostics=1&legacy=1)手动复测。

## 操作和预期结果

| 操作 | 预期结果 |
| --- | --- |
| 控制栏隐藏后依次点击 80%、20%、65% | 跳转到约 72 秒、18 秒、58.5 秒并继续播放 |
| 按住进度条拖动，再松开 | 移动时只预览目标时间，松开后执行一次定位 |
| 暂停后点击定位，或聚焦滑块后按方向键 | 显示目标位置画面并保持暂停 |
| 拖动中切换播放页激活状态 | 取消预览，停止加载分片，禁用进度条 |

需要查看事件时，从测试页的「诊断设置」打开日志。在浏览器控制台执行 `await window.playerSeekFixture.flushLogs()`，再查看 `window.playerSeekFixture.logs`。这些记录保存在当前测试页面的内存中。

结束时在两个终端分别按 `Control+C`。自动化复测命令和记录字段见[播放诊断](playback-diagnostics.md)。
