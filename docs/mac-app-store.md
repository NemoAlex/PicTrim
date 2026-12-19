# Mac App Store release plan

Keep the GitHub DMGs on Developer ID signing and notarization. Build a separate sandboxed store package. No store credentials belong in the GitHub release environment.

## 1. Confirm identity and packaging

- Check availability of the explicit App ID `com.nemoalex.pictrim` for team `X445P3GV45` and the PicTrim name in App Store Connect. Check migration from the existing Developer ID build, including preferences and container access.
- Prepare an Apple Distribution app identity, a Mac Installer Distribution identity and the matching Mac App Store provisioning profile. Inspect the generated Info.plist for bundle identifier, category, minimum OS version, marketing version and monotonically increasing build number.
- Inventory libvips and every bundled codec, license and notice for both architectures. Verify the planned store distribution terms before submission.

## 2. Validate a sandboxed prototype

- Enable App Sandbox and user-selected file read/write access. Start with the native pickers in `src/lib.rs`. Verify file drops, multiple folders and nested traversal.
- In `ui/settings.ts`, avoid assuming the sibling Output directory is writable. Ask the user to select an output folder when needed. Test manual paths, overwrite mode, temporary files, PDF image extraction and cancellation.
- Persist security-scoped bookmarks for saved input and output locations. Resolve them on relaunch and request selection again for stale or revoked access. Test relaunch, moved files and removable drives.
- Run the image and PDF regression suite on both Apple Silicon and Intel. Test on a clean account without Homebrew and check for sandbox denials and missing libraries.

## 3. Package and review

- Assemble a universal app after checking that every bundled Mach-O has both slices and compatible install names. Resolve differences between Homebrew and conda-forge dependencies before merging.
- Embed the profile, sign nested code first, sign the app with its distribution entitlements, verify the app and create a signed installer with productbuild. Validate the package before uploading to App Store Connect.
- Test through TestFlight. Prepare localized screenshots, description, support and privacy URLs, data disclosures, age rating, pricing, territories and review notes with sample workflows. Submit for review after acceptance testing and release approval.

See Apple's [sandbox file access guide](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox), [certificate overview](https://developer.apple.com/help/account/certificates/certificates-overview/) and [packaging guide](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution).
