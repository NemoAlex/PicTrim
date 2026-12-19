# 发布指南

PicTrim 的 GitHub Release 只提供三个面向用户的发布包：

- `PicTrim-<version>-macOS-arm64.dmg`
- `PicTrim-<version>-macOS-x64.dmg`
- `PicTrim-<version>-Windows-x64.zip`

macOS DMG 使用 Developer ID 证书签名并通过 Apple 公证。Windows 包中的 PicTrim.exe 使用 Certum SimplySign 企业证书签名。已发布的 v0.1.7 及更早版本不受影响。

## 发布

发布前保持 `nsh.json` 和 `Cargo.toml` 中的版本号一致，然后推送对应的 `v<version>` 标签。Release 工作流会：

1. 在 Apple Silicon、Intel Mac 和 Windows x64 runner 上分别构建。
2. Apple Silicon 执行 `nsh check` 和 `nsh test`，覆盖类型检查、Rust、PDF 样本和界面测试。Intel Mac 和 Windows 执行 `cargo test --locked --lib`，保留各平台的 Rust 和 PDF 样本测试。
3. 检查最终程序不存在动态 QPDF 依赖；macOS 继续验证完整 Mach-O 动态库闭包。
4. 签名并公证两个 macOS App 与 DMG。
5. 将构建产物保留 7 天，等待本地 Windows 签名。此时尚未创建 Release。

在已用 GitHub CLI 登录的 Mac 上执行以下命令，运行编号见 Release 工作流摘要。

```bash
python3 scripts/windows_sign.py <run-id>
```

核对标签和提交，在终端输入 SimplySign 邮箱和手机动态码。只有公开签名数据会传给 GitHub。Windows runner 从原始 ZIP 重建 EXE，检查 Authenticode、企业证书指纹和时间戳，保留其他文件。通过后自动创建包含三个附件和自动生成说明的 Release。

需要草稿时加 `--draft`。派发失败时用同一编号加 `--retry` 重发公开签名，草稿需再次加 `--draft`。工作流不会覆盖已有 Release。证书续期时同步更新 `scripts/windows_sign.py` 中的序列号与指纹。

## 依赖和缓存

Apple Silicon 使用 Homebrew 安装 libvips 并将 libarchive 加入 `PKG_CONFIG_PATH`。Intel Mac 使用 conda-forge 的预编译 libvips 8.19.0。两个平台都会先检查依赖，再编译原生库。打包时移除 Intel 构建环境的临时动态库搜索路径。

发布前如需预热缓存，在 Actions 中手动运行 Release，选择 `main`，填写当前版本。三个平台将完成编译、测试和依赖检查，跳过签名、上传和发布。缓存由主分支写入，标签构建按平台读取。

## macOS 签名配置

仅在允许 `v*` 标签的 `macos-release` 环境内配置以下 Actions Secrets。证书须属于 Nemo Alex（X445P3GV45）。

- `APPLE_CERTIFICATE_P12`
- `APPLE_CERTIFICATE_PASSWORD`
- `APPLE_ID`
- `APPLE_APP_PASSWORD`

可以在持有 Developer ID Application 证书的 Mac 上运行以下脚本进行配置：

```bash
./scripts/configure-macos-signing-secrets.sh NemoAlex/PicTrim
```

签名、公证或 Gatekeeper 验证失败时，macOS 构建会直接失败，不会发布未签名的 DMG。

## 本地构建

macOS：

```bash
nsh package --target macos
node scripts/post-build.mjs
```

Windows：

```powershell
nsh package --target windows
node scripts/post-build.mjs
```

本地构建仍会在 `release/PicTrim/` 生成便携目录（Windows 同时生成 `release/PicTrim-<version>-Windows-<arch>.zip`），但 GitHub Release 不会上传 macOS portable ZIP 或 `SHA256SUMS.txt`。

## PDF 发布门槛

- `cargo test --lib` 必须覆盖重复引用、嵌套 Form、inline image、JPEG、Flate Gray/RGB、CMYK、Indexed、ICCBased、SMask、签名、加密、损坏流和不支持编码样本。
- 安装 Poppler 后，本地测试会额外使用 `pdftotext -bbox`、`pdfinfo` 和 `pdftoppm` 比较处理前后的文字位置、页数、页面尺寸并渲染页面。
- 不支持或损坏的图片必须使整份 PDF 失败，并且正式输出位置不能出现部分文件。
- macOS arm64、macOS x64、Windows x64 最终二进制不得动态依赖 QPDF；QPDF 12.3.2、zlib 1.3.1 和 IJG libjpeg 9f 由仓库固定源码静态构建。
- PDF 视觉测试通过不替代真实签名阅读器、加密兼容性和大文件压力验证；发布前仍应抽样打开签名 PDF、空密码 PDF 和高分辨率扫描件。
