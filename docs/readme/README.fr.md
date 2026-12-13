<p>
  <img src="assets/pictrim-logo.png" alt="PicTrim - outil de traitement d'images ultra-rapide" width="360">
</p>

[English](../../README.md) | [中文](README.zh-CN.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

PicTrim est une application de bureau libre et gratuite pour redimensionner, recadrer, compresser, faire pivoter et convertir des images par lots. Elle peut aussi compresser les images intégrées aux PDF ou les extraire dans des fichiers séparés.

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/nsh-logo-solid-white.svg">
    <img src="assets/nsh-logo-solid-black.svg" alt="" width="20" height="20" align="absmiddle">
  </picture>
  L’interface utilisateur est développée avec <a href="https://nsh.dev/">NSH</a>.
</p>

**[Télécharger la dernière version](https://github.com/NemoAlex/PicTrim/releases/latest)**

- macOS · Apple Silicon (`arm64.dmg`) / Intel (`x64.dmg`)
- Windows 10 / 11 · `Windows-x64.zip`

Les builds macOS sont signés avec un certificat Developer ID et notariés par Apple. Les builds Windows ne sont actuellement pas signés et peuvent afficher un avertissement SmartScreen au premier lancement. Aucun paquet Linux n’est disponible pour le moment.

![PicTrim – Capture d’écran](assets/pictrim-screenshot-fr.png)

## Prise en main

1. Ajoutez des fichiers ou des dossiers. PicTrim accepte les formats JPG, JPEG, JFIF, PNG, WebP, BMP, TIF, TIFF, GIF et PDF.
2. Vérifiez le dossier de sortie. Par défaut, PicTrim propose un dossier `Output` à côté du premier fichier ou dossier ajouté.
3. Réglez la taille, le format de sortie (original, JPG, PNG ou WebP) et la qualité. Comparez les images avant et après traitement dans l’aperçu, puis cliquez sur **Démarrer**.

Par défaut, PicTrim limite le côté le plus long à 2 000 px, conserve le format et règle la qualité sur 85. Il laisse les petites images à leur taille initiale et ignore les fichiers de sortie existants.

## Traitement des fichiers PDF

- **Conserver l'original** produit un PDF dont les images sont recompressées et dont le texte et les éléments vectoriels sont conservés. **Les signatures numériques du PDF deviennent invalides dans la copie générée.**
- **JPG, PNG ou WebP** permet d’extraire chaque image intégrée. Une page peut en contenir plusieurs ou aucune. Par exemple, `report.pdf` peut produire `report/page-0001-image-0001.jpg`.

---

[MIT License](../../LICENSE) · [Mentions relatives aux tiers](../../THIRD_PARTY_NOTICES.md) · [Guide de développement](../development.md)
