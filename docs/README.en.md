<p align="center"><img src="../app/public/logo.png" width="108" height="108" alt=""></p>

<h1 align="center">RepublicSex</h1>

<p align="center">A third-party HG player for macOS, Windows x64, iOS, and Android.<br>
<strong>Direct connections from mainland China are not supported.</strong></p>

<p align="center">
  <a href="../README.md">简体中文</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_universal.dmg">Mac universal</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64-setup.exe">Windows installer</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64_portable.zip">Windows portable</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_build-4_ios_unsigned.ipa">iOS unsigned IPA</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_arm64-v8a.apk">Android APK</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/releases/latest">Release notes</a> ·
  <a href="README.md">Documentation in Chinese</a> ·
  <a href="https://github.com/Orxooo/RepublicSex/issues/new/choose">Report an issue</a>
</p>

![The dark player with a queue and floating controls](assets/player.jpg)

**RepublicSex 0.0.4** is a third-party HG player for macOS, Windows x64, iOS, and Android built with Tauri 2, React, TypeScript and Rust. The app has a Chinese interface.

The third-party service contains adult material. This project is intended for adults and does not host videos. Both screenshots use local demo media, fictional titles and sample viewing data.

## Playback controls

**On iPhone, iPad, and Android**, swipe up or down to switch titles. Tap the bottom-left button to play or pause, or open **…** to choose a speed from 0.5× to 2×. Tap the video to hide or show the controls.

**On Mac and Windows**, drag the time display or the background to move all three control panels together. Double-click to reset their position. Press **H** to hide or restore the controls.

On desktop, choose the mini player under **More playback options** to browse categories without interrupting your episode. Drag the bottom bar to move the player. Restore it to return to the same episode and position. The Picture in Picture option in the same menu lets you watch over other apps where supported.

![Light mode with the mini player over the catalog](assets/floating.jpg)

- Browse new arrivals, originals, collections and three rankings. The app labels the fallback chart when the primary trending page is unavailable.
- Shuffle the queue or filter out titles in your local history of up to 80 shows.
- Resume from your library. The player remembers the episode and position and preloads the next episode near the end of the current one.

| Key | Action | Key | Action |
| --- | --- | --- | --- |
| Space | Play or pause | M | Toggle mute |
| ← / → | Seek 5 seconds | ↑ / ↓ | Previous or next title |
| E | Episodes | C | Comments |
| T | Theater mode | F | Full screen |
| / | Search | Esc | Close panel or go back |

## Download and install

> **Direct connections from mainland China are not supported.** Check that your device can reach the HG website and video service. Use Fixed Line 1 for sign-in. Resolve any certificate errors before entering your credentials.

- **Mac (Apple Silicon or Intel)** — Open the [universal DMG](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_universal.dmg) and drag RepublicSex into Applications. The app is ad hoc signed and has not been notarized by Apple.
- **Windows x64** — Run the [installer](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64-setup.exe) or extract the [portable ZIP](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_x64_portable.zip) and launch `RepublicSex.exe`. The portable version requires [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Both builds are unsigned and save data in your user profile.
- **iOS and iPadOS 17.1 or later** — Sign the [unsigned IPA, Build 4](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_build-4_ios_unsigned.ipa) before installing it. Check the build under **我的 → 设置 → 关于 RepublicSex**.
- **Android 7.0 or later (ARM64)** — Download and open the [signed APK](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/RepublicSex_0.0.4_arm64-v8a.apk). Keep Android System WebView up to date.

If you installed an Android debug build, uninstall it before installing the release APK. The two builds use different signing keys. Uninstalling clears local app data.

[SHA-256 checksums](https://github.com/Orxooo/RepublicSex/releases/download/v0.0.4/SHA256SUMS.txt)

## Build on macOS

Install Xcode Command Line Tools, stable Rust, Node.js 22.12 or newer and pnpm 10.

```sh
git clone https://github.com/Orxooo/RepublicSex.git
cd RepublicSex/app
pnpm install --frozen-lockfile
pnpm app:dev
```

Run `pnpm app:build --bundles app` to create an ad hoc signed, unnotarized app at `src-tauri/target/release/bundle/macos/RepublicSex.app`. Use the Tauri development command for playback. The browser-only server lacks native media commands.

For iOS 17.1 or later, install Xcode, XcodeGen, libimobiledevice and CocoaPods. Run `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` and `pnpm ios:unsigned` from `app/`. The IPA in `src-tauri/gen/apple/build/unsigned/` needs signing before installation. The filename and the About screen include the iOS build number. Local builds increment a per-user counter using Python 3. GitHub Actions uses the workflow run number and attempt, such as `12.2`.

## Privacy and contributions

The app stores viewing progress, searches and preferences locally. Signing in saves the service session token in a plaintext file in the app data directory. Keep `session.json`, signed stream URLs, account details and unredacted logs out of public reports.

See the [contribution guide](../.github/CONTRIBUTING.md), [development notes](development.md) and [data storage guide](security.md).

## Credits and license

RepublicSex continues the [Apple adaptation](https://github.com/LNPANDY/HGhub-MacOS-iOS-Version) of [Minireel/HGhub](https://github.com/Minireel/HGhub). The project drew on [vps1986/hghub-clone](https://github.com/vps1986/hghub-clone) for playback and failover. Interface icons are from [Phosphor Icons](../app/src/licenses/phosphor-icons.txt).

[PolyForm Noncommercial 1.0.0](../LICENSE) permits noncommercial use. When distributing copies, include the terms or their URL and retain the [required notice](upstreams.md).

> Required Notice: Copyright (c) 2026 Orxooo (https://github.com/Orxooo/RepublicSex) — Original contributions to RepublicSex

> Required Notice: Copyright (c) 2026 HGhub contributors (https://github.com/Minireel/HGhub)
