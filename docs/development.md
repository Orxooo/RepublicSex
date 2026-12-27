# 开发与测试

应用代码、依赖和构建配置集中在 [app/](../app/)。第一段命令从仓库根目录开始，后续命令在 `app/` 内执行。移动端的浏览器布局检查只覆盖网页界面，原生安装、系统播放器和手势还需要相应平台验证。

## 在 Windows x64 运行

按 [Tauri 的 Windows 环境说明](https://v2.tauri.app/start/prerequisites/#windows) 准备 Microsoft C++ Build Tools（使用 C++ 的桌面开发）、WebView2 Runtime 和 Rust stable MSVC。安装 Node.js 22.12 或更新版本及 pnpm 10 后，在仓库根目录执行以下命令。

```powershell
cd app
pnpm install --frozen-lockfile
pnpm tauri build --bundles nsis
```

安装程序位于 `src-tauri/target/release/bundle/nsis/`。开发时可以运行 `pnpm app:dev`。

[Windows 构建工作流](../.github/workflows/build-windows.yml) 支持手动选择分支。它会检查安装程序和便携版窗口，再用独立的测试版本在 WebView2 中验证播放和窗口操作。[测试脚本](../app/scripts/test-windows.mjs) 模拟片单、详情和播放地址，使用本机代理提供 30 秒 HLS 测试视频。播放清单改写、分片读取和解码由应用执行。测试通过后上传安装包和便携版。该测试不需要账号，也不验证第三方线路的可用性。

## 在 macOS 运行

准备 Xcode 命令行工具、Rust stable（项目声明的最低版本为 1.90）、Node.js 22.12 或更新版本和 pnpm 10。仓库已包含 Tauri CLI 依赖。

```sh
cd app
pnpm install --frozen-lockfile
pnpm app:dev
```

开发窗口会请求实际内容服务。Tauri 会自动启动 Vite，占用本机端口 `1420`。只运行 `pnpm dev` 时，浏览器缺少 Tauri 原生命令，适合打开下方的测试页。

## 构建本机应用

```sh
pnpm app:build --bundles app
```

构建会先执行类型检查并生成 `dist/`，随后编译 Rust 并打包。默认产物为 `src-tauri/target/release/bundle/macos/RepublicSex.app`。指定 `CARGO_TARGET_DIR` 时，产物位于该目录下的 `release/bundle/macos/`。

[macOS 配置](../app/src-tauri/tauri.macos.conf.json) 使用本地临时签名（ad hoc）。此构建不含 Developer ID 公证。发布前请核对[许可证和署名](upstreams.md)。

## 本地测试

安装依赖后，先执行以下命令。直接调用 Cargo 之前先构建前端，Tauri 编译阶段会读取 `dist/`。

```sh
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
```

浏览器测试使用本地页面和模拟接口。首次运行需要下载 Chromium。播放测试还需要命令行可用的 FFmpeg，包含 libx264 与 AAC 编码器。

```sh
pnpm exec playwright-core install chromium
pnpm test:api-loading
pnpm test:playback
```

| 命令 | 主要检查 | 结果目录 |
| --- | --- | --- |
| `pnpm test:api-loading` | 首页错误与重试、分类刷新、排序、专题、榜单和搜索 | `test-results/api-loading/` |
| `pnpm test:playback` | 进度条、暂停、解码恢复、切页与缓冲 | `test-results/playback/` |

每次运行会新建独立目录。各场景及报告阅读方法见[播放诊断](playback-diagnostics.md)。针对 macOS WebKit 取消请求时的异常处理，可另行运行 `bash scripts/test-macos-webkit-exception.sh`。

手动验证文章清洗和安全设置时，运行 `pnpm dev --host 127.0.0.1`，在浏览器打开 [正文清洗测试](http://127.0.0.1:1420/tests/html-security.html) 或 [设置持久化测试](http://127.0.0.1:1420/tests/security-settings.html)。测试页会显示结果。

## 按需检查真实服务

以下命令会请求第三方服务。第一组读取公开目录、榜单和分类排序，第二组请求首页与实际播放资源。默认的 Rust 测试会跳过这几项。

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib -- --ignored catalog::tests::live
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib -- --ignored net::tests::live_public_feed media::tests::live_play_chain
```

如果本地样片正常而联网失败，先记录失败发生在目录、播放地址还是媒体传输阶段。真实结果会受到线路、内容是否仍可用和上游接口变动影响。其他标记为 `#[ignore]` 的测试可能需要专用代理、临时目录或有效的封面地址，运行前请查看对应测试说明。

## 构建未签名的 iOS 版

在 Mac 上安装完整的 Xcode、Rust、Node.js 和 pnpm，准备好 Python 3、XcodeGen、libimobiledevice 和 CocoaPods。完成前面的 `pnpm install --frozen-lockfile` 后，在 `app/` 目录执行以下命令。

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
pnpm ios:unsigned
```

[打包脚本](../app/scripts/build-ios-unsigned.sh) 首次运行时初始化 Xcode 工程，随后构建 ARM64 发行版。IPA、许可证和图标署名保存在 `src-tauri/gen/apple/build/unsigned/`。[iOS 构建工作流](../.github/workflows/build-ios.yml) 使用同一条命令。安装到 iPhone 或 iPad 前需要自行签名。

### iOS 构建号

使用 `pnpm ios:build` 或 `pnpm ios:unsigned` 时，[构建脚本](../app/scripts/build-ios.sh)通过 [Tauri 的 iOS 配置](https://v2.tauri.app/reference/config/#iosconfig)设置 [CFBundleVersion](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundleversion)。版本号保持独立。例如 `RepublicSex_0.0.3_build-3_ios_unsigned.ipa` 在「我的 → 设置 → 关于 RepublicSex」中显示为 `0.0.3 (Build 3)`。

- 同一 Mac 用户的各个工作目录共用 `~/Library/Application Support/RepublicSex/ios-build-number`。首次本地构建从 1 开始，之后每次递增。编号在编译前分配，构建失败时可能跳号。
- GitHub Actions 使用工作流运行编号和尝试次数，例如 `12.2` 表示第 12 次运行的第 2 次尝试。下载的制品与 IPA 使用相同的文件名主体。CI 和本机分别计数。

### iOS 运行和验证

最低系统版本为 iOS / iPadOS 17.1。iPhone 从 [WebKit 17.1](https://webkit.org/blog/14735/webkit-features-in-safari-17-1/) 开始提供播放器使用的 Managed Media Source。视频通过应用内的媒体代理加载，目录、选集和续播与桌面版共用代码。

在现有模拟器上运行开发版可使用 `pnpm ios:dev`。竖屏和全屏沿用 Mac 版的三段式悬浮播放栏。点击左侧按钮暂停或继续，拖动中间的进度条定位，点击右侧「…」选择 0.5×、0.75×、1×、1.25×、1.5× 或 2×。拖动时间数字可以移动播放栏。轻触画面可以隐藏或恢复控件，双击切换播放状态，长按临时加速。

复测上下翻页时，先滑过半屏再拉回，确认原视频继续播放。连续上下翻页后，检查影片、标题和进度是否一致。进入全屏再退出，确认当前影片和进度不变。

## Android

安卓版本沿用移动端界面、hls.js 和 Rust 媒体代理。最低安装版本为 Android 7.0（API 24）。实际播放依赖系统 WebView 的 Media Source 和视频解码能力，建议先更新 Android System WebView。

### 构建 ARM64 调试版

准备 JDK、Android SDK Command-line Tools、Rust 和 pnpm。以下示例使用 macOS 的 SDK 默认目录，在 `app/` 下执行。

```sh
export JAVA_HOME="$(/usr/libexec/java_home)"
export ANDROID_HOME="$HOME/Library/Android/sdk"
export NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH"

sdkmanager --licenses
sdkmanager "platform-tools" "platforms;android-36" "platforms;android-37.0" "build-tools;37.0.0" "ndk;28.2.13676358"
rustup target add aarch64-linux-android
pnpm install --frozen-lockfile
pnpm android:init --ci --skip-targets-install
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_STRIP=symbols pnpm android:build --ci --apk --debug --target aarch64
```

APK 输出到 `src-tauri/gen/android/app/build/outputs/apk/`。日常开发可在已有模拟器上运行 `pnpm android:dev`。修改原生代码时编辑 [AndroidHostPlugin.kt](../app/src-tauri/android/AndroidHostPlugin.kt)，开发与构建命令会自动同步插件和应用图标到生成目录。[Android 构建工作流](../.github/workflows/build-android.yml) 分别生成 ARM64、ARMv7 和 x86_64 安装包，发行签名依赖仓库配置的密钥。

### 运行检查

- 在首页播放横向视频，切换全屏、拖动进度并调整倍速。使用系统返回手势，确认先关闭已打开的菜单，再退出全屏，播放位置保持不变。
- 分别在播放和暂停时切到后台再返回，确认只有原先播放中的视频恢复播放。
- 打开搜索或登录，检查软键盘、状态栏和底部导航栏是否遮挡输入框与按钮。打开「我的 → 设置 → 关于 RepublicSex」，按返回键应先关闭弹窗，再返回片库。
