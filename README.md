<p>
  <img src="docs/readme/assets/pictrim-logo.png" alt="PicTrim - Ultra-fast image processing tool" width="360">
</p>

[English](README.md) | [中文](docs/readme/README.zh-CN.md) | [日本語](docs/readme/README.ja.md) | [한국어](docs/readme/README.ko.md) | [Français](docs/readme/README.fr.md) | [Deutsch](docs/readme/README.de.md)

PicTrim is a free, open-source desktop app for resizing, cropping, compressing, rotating and converting images in batches. It can also compress images inside PDFs or extract them as separate files.

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/readme/assets/nsh-logo-solid-white.svg">
    <img src="docs/readme/assets/nsh-logo-solid-black.svg" alt="" width="20" height="20" align="absmiddle">
  </picture>
  The UI is built with <a href="https://nsh.dev/">NSH</a>.
</p>

**[Download the latest release](https://github.com/NemoAlex/PicTrim/releases/latest)**

- macOS · Apple Silicon (`arm64.dmg`) / Intel (`x64.dmg`)
- Windows 10 / 11 · `Windows-x64.zip`

macOS release builds are signed with a Developer ID certificate and notarized by Apple. Windows builds are currently unsigned and may show a SmartScreen warning on first launch. No Linux package is available yet.

![PicTrim](docs/readme/assets/pictrim-screenshot-en.png)

## Quick start

1. Add files or folders. Supported inputs include JPG, JPEG, JFIF, PNG, WebP, BMP, TIF, TIFF, GIF and PDF.
2. Check the output folder. PicTrim suggests an `Output` folder next to the first file or folder you add.
3. Choose a size, output format (original, JPG, PNG or WebP) and quality. Use **Preview** to compare an image before and after processing, then click **Start**.

The initial settings limit the longest side to 2,000 px, keep the original format and set quality to 85. Smaller images stay at their original size. Existing outputs are skipped by default.

## PDF processing

- **Keep original** saves a PDF with its embedded images recompressed. Text and vector graphics remain in the document. **Rewriting a signed PDF invalidates its digital signatures.**
- **JPG, PNG or WebP** extracts embedded images individually. A page can contain several images or none. For example, `report.pdf` can produce `report/page-0001-image-0001.jpg`.

---

[MIT License](LICENSE) · [Third-party notices](THIRD_PARTY_NOTICES.md) · [Development guide](docs/development.md)
