#!/usr/bin/env bash

set -euo pipefail

if ! command -v gh >/dev/null 2>&1; then
  echo "Error: GitHub CLI (gh) is required: https://cli.github.com/" >&2
  exit 1
fi

if ! command -v openssl >/dev/null 2>&1; then
  echo "Error: openssl is required." >&2
  exit 1
fi

if ! gh auth status >/dev/null 2>&1; then
  echo "Error: GitHub CLI is not authenticated. Run: gh auth login" >&2
  exit 1
fi

repo="${1:-NemoAlex/PicTrim}"
if [[ "$repo" != "NemoAlex/PicTrim" ]] ||
   [[ "$(gh api "repos/$repo/environments/macos-release" --jq '.deployment_branch_policy.custom_branch_policies')" != true ]] ||
   [[ "$(gh api "repos/$repo/environments/macos-release/deployment-branch-policies" --paginate --jq '.branch_policies[] | [.type,.name] | join("/")')" != 'tag/v*' ]]; then
  echo "Expected PicTrim macos-release restricted to v* tags." >&2
  exit 1
fi

read -r -p "Developer ID Application .p12 path: " p12_path
if [[ "$p12_path" == "~/"* ]]; then
  p12_path="$HOME/${p12_path:2}"
fi
if [[ ! -f "$p12_path" ]]; then
  echo "Error: file not found: $p12_path" >&2
  exit 1
fi

read -r -s -p ".p12 export password: " mac_csc_key_password
echo
read -r -p "Apple ID email: " apple_id
read -r -s -p "Apple app-specific password: " apple_app_specific_password
echo
if [[ -z "$mac_csc_key_password" || -z "$apple_id" || -z "$apple_app_specific_password" ]]; then
  echo "Missing signing credentials" >&2
  exit 1
fi
echo "Writing macOS signing secrets to $repo ..."
openssl base64 -A -in "$p12_path" | gh secret set APPLE_CERTIFICATE_P12 --repo "$repo" --env macos-release
printf '%s' "$mac_csc_key_password" | gh secret set APPLE_CERTIFICATE_PASSWORD --repo "$repo" --env macos-release
printf '%s' "$apple_id" | gh secret set APPLE_ID --repo "$repo" --env macos-release
printf '%s' "$apple_app_specific_password" | gh secret set APPLE_APP_PASSWORD --repo "$repo" --env macos-release

unset mac_csc_key_password apple_app_specific_password

echo "Done. Configured:"
gh secret list --repo "$repo" --env macos-release | awk '$1 ~ /^(APPLE_CERTIFICATE_P12|APPLE_CERTIFICATE_PASSWORD|APPLE_ID|APPLE_APP_PASSWORD)$/ { print "- " $1 }'
