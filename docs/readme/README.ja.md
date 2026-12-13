<p>
  <img src="assets/pictrim-logo.png" alt="PicTrim - 超高速画像処理ツール" width="360">
</p>

[English](../../README.md) | [中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

PicTrim は無料のオープンソースデスクトップアプリです。画像の一括リサイズ、切り抜き、圧縮、回転、形式変換に加え、PDF 内の画像の圧縮や抽出もできます。

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nsh-logo-solid-white.svg">
    <img src="assets/nsh-logo-solid-black.svg" alt="" width="20" height="20" align="absmiddle">
  </picture>
  UI は <a href="https://nsh.dev/">NSH</a> で構築しています。
</p>

**[最新版をダウンロード](https://github.com/NemoAlex/PicTrim/releases/latest)**

- macOS · Apple Silicon (`arm64.dmg`) / Intel (`x64.dmg`)
- Windows 10 / 11 · `Windows-x64.zip`

macOS リリースビルドは Developer ID 証明書で署名され、Apple の公証を受けています。Windows ビルドは現在未署名のため、初回起動時に SmartScreen の警告が表示される場合があります。Linux 版はまだ配布していません。

![PicTrim – スクリーンショット](assets/pictrim-screenshot-ja.png)

## 使い方

1. ファイルまたはフォルダーを追加します。対応形式は JPG、JPEG、JFIF、PNG、WebP、BMP、TIF、TIFF、GIF、PDF です。
2. 出力先を確認します。初期設定では、最初に追加したファイルまたはフォルダーと同じ階層の `Output` が選ばれます。
3. サイズ、出力形式（元の形式、JPG、PNG、WebP）、品質を設定し、プレビューで処理前後の画像を比較してから「開始」をクリックします。

初期設定では長辺の上限は 2000 px、品質は 85 で、元の形式を維持します。小さい画像は拡大せず、出力先に存在するファイルはスキップします。

## PDF ファイルの処理

- **元の形式を保持** を選ぶと、埋め込み画像を再圧縮し、テキストとベクター画像を残した PDF を保存します。**保存した PDF では元の電子署名が無効になります。**
- **JPG、PNG、WebP** を選ぶと、埋め込み画像を個別に抽出します。ページごとに画像の数は異なり、画像がない場合もあります。出力例は `report/page-0001-image-0001.jpg` です。

---

[MIT License](../../LICENSE) · [サードパーティに関する表記](../../THIRD_PARTY_NOTICES.md) · [開発ガイド](../development.md)
