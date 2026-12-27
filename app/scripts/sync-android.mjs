import { cpSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL("../src-tauri/", import.meta.url));
const main = join(root, "gen/android/app/src/main");
if (!existsSync(main)) throw new Error("请先运行 pnpm android:init 生成 Android 工程");

cpSync(join(root, "icons/android"), join(main, "res"), { recursive: true });
cpSync(join(root, "android/AndroidHostPlugin.kt"), join(main, "java/com/hghub/huangguo/AndroidHostPlugin.kt"));
