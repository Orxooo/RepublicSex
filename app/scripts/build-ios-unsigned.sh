#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

apple=src-tauri/gen/apple
if [[ ! -d "$apple/republicsex.xcodeproj" ]]; then
  pnpm ios:init --ci --skip-targets-install
fi
pnpm ios:build --ci --no-sign --archive-only --features custom-protocol

app="$apple/build/republicsex_iOS.xcarchive/Products/Applications/RepublicSex.app"
info="$app/Info.plist"
executable=$(plutil -extract CFBundleExecutable raw "$info")
version=$(plutil -extract CFBundleShortVersionString raw "$info")
build=$(plutil -extract CFBundleVersion raw "$info")
if [[ -z "$build" || "$build" == "$version" ]]; then
  echo "Missing iOS build number in the archive." >&2
  exit 1
fi
[[ -s "$app/$executable" && $(plutil -extract DTPlatformName raw "$info") == iphoneos ]]
if codesign -d "$app" 2>/dev/null || [[ -e "$app/embedded.mobileprovision" ]]; then
  echo "Expected an unsigned application without a provisioning profile." >&2
  exit 1
fi
if LC_ALL=C grep -aFq 'localhost:1420' "$app/$executable"; then
  echo "Development URL found in the iOS executable." >&2
  exit 1
fi

output="$apple/build/unsigned"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/Payload" "$output"
ditto --norsrc "$app" "$stage/Payload/RepublicSex.app"
stem="RepublicSex_${version}_build-${build}_ios_unsigned"
ipa="$stem.ipa"
ditto -c -k --norsrc --keepParent "$stage/Payload" "$stage/$ipa"
cp ../LICENSE src/licenses/phosphor-icons.txt "$output/"
mv "$stage/$ipa" "$output/"
if [[ -n ${GITHUB_OUTPUT:-} ]]; then
  echo "artifact=$stem" >> "$GITHUB_OUTPUT"
fi
echo "$output/$ipa"
