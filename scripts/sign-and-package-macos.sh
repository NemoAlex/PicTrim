#!/usr/bin/env bash

set -euo pipefail
umask 077

required_variables=(
  APPLE_CERTIFICATE_P12
  APPLE_CERTIFICATE_PASSWORD
  APPLE_ID
  APPLE_APP_PASSWORD
  APPLE_TEAM_ID
)
for variable_name in "${required_variables[@]}"; do
  if [[ -z "${!variable_name:-}" ]]; then
    echo "Error: required macOS signing variable is missing: $variable_name" >&2
    exit 1
  fi
done

if [[ ! "$APPLE_TEAM_ID" =~ ^[A-Za-z0-9]{10}$ ]]; then
  echo "Error: APPLE_TEAM_ID must contain exactly 10 letters or digits." >&2
  exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
release_dir="$root/release"
app_path="$release_dir/PicTrim/PicTrim.app"
version="$(node -p "require('$root/nsh.json').version")"
case "$(uname -m)" in
  arm64) arch="arm64" ;;
  x86_64) arch="x64" ;;
  *) echo "Error: unsupported macOS architecture: $(uname -m)" >&2; exit 1 ;;
esac

if [[ ! -d "$app_path" ]]; then
  echo "Error: application bundle not found: $app_path" >&2
  echo 'Run "nsh package --target macos && node scripts/post-build.mjs" before this script.' >&2
  exit 1
fi

work_dir="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/pictrim-sign.XXXXXX")"
keychain_path="$work_dir/signing.keychain-db"
certificate_path="$work_dir/developer-id.p12"
keychain_password="$(openssl rand -base64 32)"
verify_mount="$work_dir/verify-mount"
dmg_mounted=false

cleanup() {
  if [[ "$dmg_mounted" == "true" ]]; then
    hdiutil detach "$verify_mount" >/dev/null 2>&1 || true
  fi
  security delete-keychain "$keychain_path" >/dev/null 2>&1 || true
  rm -rf "$work_dir"
}
trap cleanup EXIT

printf '%s' "$APPLE_CERTIFICATE_P12" | openssl base64 -d -A -out "$certificate_path"
security create-keychain -p "$keychain_password" "$keychain_path"
security unlock-keychain -p "$keychain_password" "$keychain_path"
security set-keychain-settings -lut 21600 "$keychain_path"

keychain_search_list=("$keychain_path")
while IFS= read -r existing_keychain; do
  existing_keychain="${existing_keychain//\"/}"
  existing_keychain="${existing_keychain#"${existing_keychain%%[![:space:]]*}"}"
  if [[ -n "$existing_keychain" && "$existing_keychain" != "$keychain_path" ]]; then
    keychain_search_list+=("$existing_keychain")
  fi
done < <(security list-keychains -d user)
security list-keychains -d user -s "${keychain_search_list[@]}"

security import "$certificate_path" -f pkcs12 -x \
  -k "$keychain_path" \
  -P "$APPLE_CERTIFICATE_PASSWORD" \
  -T /usr/bin/codesign \
  -T /usr/bin/security
security set-key-partition-list \
  -S apple-tool:,apple:,codesign: \
  -s \
  -k "$keychain_password" \
  "$keychain_path" >/dev/null

identity="$(security find-identity -v -p codesigning "$keychain_path" \
  | sed -nE 's/^[[:space:]]*[0-9]+\) [A-F0-9]{40} "(Developer ID Application:.*)"$/\1/p' \
  | head -n 1)"
if [[ "$identity" != "Developer ID Application: Nemo Alex (X445P3GV45)" || "$APPLE_TEAM_ID" != X445P3GV45 ]]; then
  echo "Error: expected the Nemo Alex Developer ID Application identity and team X445P3GV45." >&2
  security find-identity -v -p codesigning "$keychain_path" >&2 || true
  exit 1
fi

dmg_stage="$work_dir/dmg"
staged_app="$dmg_stage/PicTrim.app"
mkdir -p "$dmg_stage"
ditto "$app_path" "$staged_app"
node "$root/scripts/verify-macos-app.mjs" "$staged_app"

echo "Signing nested macOS libraries..."
frameworks_path="$staged_app/Contents/Frameworks"
if [[ -d "$frameworks_path" ]]; then
  while IFS= read -r -d '' candidate; do
    if file "$candidate" | grep -q 'Mach-O'; then
      codesign --force \
        --options runtime \
        --timestamp \
        --sign "$identity" \
        --keychain "$keychain_path" \
        "$candidate"
    fi
  done < <(find "$frameworks_path" -type f -print0)
fi

codesign --force \
  --options runtime \
  --timestamp \
  --sign "$identity" \
  --keychain "$keychain_path" \
  "$staged_app"
codesign --verify --deep --strict --verbose=2 "$staged_app"

notary_zip="$work_dir/PicTrim-notarization.zip"
ditto -c -k --keepParent "$staged_app" "$notary_zip"
xcrun notarytool submit "$notary_zip" \
  --apple-id "$APPLE_ID" \
  --password "$APPLE_APP_PASSWORD" \
  --team-id "$APPLE_TEAM_ID" \
  --wait
xcrun stapler staple "$staged_app"
xcrun stapler validate "$staged_app"
codesign --verify --deep --strict --verbose=2 "$staged_app"
spctl --assess --type execute --verbose=4 "$staged_app"

echo "Creating signed and notarized DMG..."
ln -s /Applications "$dmg_stage/Applications"
dmg_path="$release_dir/PicTrim-${version}-macOS-${arch}.dmg"
rm -f "$dmg_path"
hdiutil create \
  -volname "PicTrim ${version}" \
  -srcfolder "$dmg_stage" \
  -ov \
  -format UDZO \
  "$dmg_path"
codesign --force \
  --timestamp \
  --sign "$identity" \
  --keychain "$keychain_path" \
  "$dmg_path"
codesign --verify --strict --verbose=2 "$dmg_path"
xcrun notarytool submit "$dmg_path" \
  --apple-id "$APPLE_ID" \
  --password "$APPLE_APP_PASSWORD" \
  --team-id "$APPLE_TEAM_ID" \
  --wait
xcrun stapler staple "$dmg_path"
xcrun stapler validate "$dmg_path"
spctl --assess --type open \
  --context context:primary-signature \
  --verbose=4 \
  "$dmg_path"

echo "Verifying the application inside the finished DMG..."
mkdir -p "$verify_mount"
hdiutil attach \
  -nobrowse \
  -readonly \
  -mountpoint "$verify_mount" \
  "$dmg_path" >/dev/null
dmg_mounted=true
mounted_app="$verify_mount/PicTrim.app"
codesign --verify --deep --strict --verbose=2 "$mounted_app"
xcrun stapler validate "$mounted_app"
spctl --assess --type execute --verbose=4 "$mounted_app"
node "$root/scripts/verify-macos-app.mjs" "$mounted_app"
hdiutil detach "$verify_mount" >/dev/null
dmg_mounted=false

echo "Signed and notarized macOS artifacts are ready in $release_dir"
