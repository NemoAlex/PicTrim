<p>
  <img src="assets/pictrim-logo.png" alt="PicTrim - ultraschnelles Bildverarbeitungstool" width="360">
</p>

[English](../../README.md) | [中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

PicTrim ist eine kostenlose Open-Source-Desktopanwendung, mit der Sie Bilder stapelweise skalieren, zuschneiden, komprimieren, drehen und konvertieren können. Auch in PDFs eingebettete Bilder lassen sich komprimieren oder einzeln extrahieren.

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nsh-logo-solid-white.svg">
    <img src="assets/nsh-logo-solid-black.svg" alt="" width="20" height="20" align="absmiddle">
  </picture>
  Die Benutzeroberfläche wurde mit <a href="https://nsh.dev/">NSH</a> entwickelt.
</p>

**[Neueste Version herunterladen](https://github.com/NemoAlex/PicTrim/releases/latest)**

- macOS · Apple Silicon (`arm64.dmg`) / Intel (`x64.dmg`)
- Windows 10 / 11 · `Windows-x64.zip`

macOS-Release-Builds sind mit einem Developer-ID-Zertifikat signiert und von Apple notarisiert. Windows-Builds sind derzeit nicht signiert und können beim ersten Start eine SmartScreen-Warnung anzeigen. Für Linux gibt es noch kein Paket.

![PicTrim – Bildschirmfoto](assets/pictrim-screenshot-de.png)

## Schnellstart

1. Fügen Sie Dateien oder Ordner hinzu. PicTrim unterstützt JPG, JPEG, JFIF, PNG, WebP, BMP, TIF, TIFF, GIF und PDF.
2. Prüfen Sie den Ausgabeordner. PicTrim schlägt den Ordner `Output` auf derselben Ebene wie die zuerst hinzugefügte Datei oder den ersten Ordner vor.
3. Wählen Sie Größe, Ausgabeformat (Original, JPG, PNG oder WebP) und Qualität. Vergleichen Sie Original und Ergebnis in der Vorschau und klicken Sie auf **Starten**.

Standardmäßig begrenzt PicTrim die längste Seite auf 2000 Pixel, behält das Originalformat bei und setzt die Qualität auf 85. Kleinere Bilder werden nicht vergrößert. Vorhandene Ausgabedateien werden übersprungen.

## Verarbeitung von PDF-Dateien

- **Originalformat behalten** speichert eine PDF mit neu komprimierten Bildern. Text und Vektorgrafiken bleiben erhalten. **Digitale Signaturen sind in der neu gespeicherten PDF ungültig.**
- **JPG, PNG oder WebP** extrahiert eingebettete Bilder einzeln. Eine Seite kann mehrere Bilder oder auch keines enthalten. Aus `report.pdf` kann beispielsweise `report/page-0001-image-0001.jpg` entstehen.

---

[MIT License](../../LICENSE) · [Drittanbieterhinweise](../../THIRD_PARTY_NOTICES.md) · [Entwicklerhandbuch](../development.md)
