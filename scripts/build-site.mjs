// gh release view --json tagName,assets | node scripts/build-site.mjs
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'

const release = JSON.parse(readFileSync(0, 'utf8'))
if (!/^v[\d.]+$/.test(release.tagName)) throw Error('Unexpected release tag')
const translations = JSON.parse(readFileSync('site/locales.json', 'utf8'))
for (const [locale, copy] of Object.entries(translations)) {
  for (const key of Object.keys(translations.en)) {
    if (!copy[key]?.trim()) throw Error('Missing translation: ' + locale + '.' + key)
  }
}
const screenshots = Object.keys(translations).map(locale => 'docs/readme/assets/pictrim-screenshot-' + locale + '.png')
const output = 'release/site'
mkdirSync(output, { recursive: true })
for (const file of ['site/app.js', 'site/style.css', 'site/landscape.svg', 'assets/icon.png',
  ...screenshots]) {
  copyFileSync(file, output + '/' + file.split('/').pop())
}
const html = readFileSync('site/index.html', 'utf8')
  .replace(/{{(\w+)}}/g, (_, key) => {
    if (key === 'version') return release.tagName
    if (key === 'translations') return JSON.stringify(translations).replaceAll('<', '\\u003c')
    return translations.en[key].replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
  })
  .replace(/data-package="([^"]+)"/g, (attribute, suffix) => {
    const name = 'PicTrim-' + release.tagName.slice(1) + '-' + suffix
    if (!release.assets.some(asset => asset.name === name)) throw Error('Missing ' + name)
    return attribute + ' href="https://github.com/NemoAlex/PicTrim/releases/download/' + release.tagName + '/' + name + '"'
  })
writeFileSync(output + '/index.html', html)
