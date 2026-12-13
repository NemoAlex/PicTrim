<p>
  <img src="assets/pictrim-logo.png" alt="PicTrim - 超快图片处理工具" width="360">
</p>

[English](../../README.md) | [中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

PicTrim 是一款免费开源的图片批处理工具，支持缩放、裁剪、压缩、旋转和格式转换，也能压缩或提取 PDF 中的图片。

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nsh-logo-solid-white.svg">
    <img src="assets/nsh-logo-solid-black.svg" alt="" width="20" height="20" align="absmiddle">
  </picture>
  UI 使用 <a href="https://nsh.dev/">NSH</a> 构建。
</p>

**[下载最新版本](https://github.com/NemoAlex/PicTrim/releases/latest)**

- macOS · Apple Silicon (`arm64.dmg`) / Intel (`x64.dmg`)
- Windows 10 / 11 · `Windows-x64.zip`

macOS 发布构建已使用 Developer ID 证书签名并通过 Apple 公证。Windows 构建目前尚未签名，首次打开时可能显示 SmartScreen 警告。暂未提供 Linux 安装包。

![PicTrim 界面截图](assets/pictrim-screenshot-zh-CN.png)

## 快速上手

1. 添加文件或文件夹。支持 JPG、JPEG、JFIF、PNG、WebP、BMP、TIF、TIFF、GIF 和 PDF。
2. 确认输出目录。首次添加文件或文件夹时，PicTrim 默认将输出目录设为与它同级的 `Output` 文件夹。
3. 设置尺寸、输出格式（原格式、JPG、PNG 或 WebP）和质量。点击「预览」对比图片处理前后的效果，确认后点击「开始处理」。

首次使用时，图片最长边限制为 2000 像素，质量为 85，保持原格式。默认不放大小图，跳过已存在的输出文件。

## PDF 文件处理

- 选择「保持原格式」会重新压缩内嵌图片，输出仍为 PDF，并保留文字和矢量图形。重新保存后，原有数字签名会失效。
- 选择 **JPG、PNG 或 WebP** 会逐张导出内嵌图片。每页可能有多张图片，也可能没有。例如，`report.pdf` 中的第一张图片可能保存为 `report/page-0001-image-0001.jpg`。

---

[MIT License](../../LICENSE) · [第三方声明](../../THIRD_PARTY_NOTICES.md) · [开发指南](../development.md)
