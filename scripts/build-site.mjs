// gh release view --json tagName,assets | node scripts/build-site.mjs
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'

const release = JSON.parse(readFileSync(0, 'utf8'))
if (!/^v[\d.]+$/.test(release.tagName)) throw Error('Unexpected release tag')
const output = 'release/site'
mkdirSync(output, { recursive: true })
for (const file of ['site/app.js', 'site/style.css', 'site/landscape.svg', 'assets/icon.png',
  'docs/readme/assets/pictrim-screenshot-en.png', 'docs/readme/assets/pictrim-screenshot-zh-CN.png']) {
  copyFileSync(file, output + '/' + file.split('/').pop())
}
const html = readFileSync('site/index.html', 'utf8')
  .replaceAll('{{version}}', release.tagName)
  .replace(/data-package="([^"]+)"/g, (attribute, suffix) => {
    const name = 'PicTrim-' + release.tagName.slice(1) + '-' + suffix
    if (!release.assets.some(asset => asset.name === name)) throw Error('Missing ' + name)
    return attribute + ' href="https://github.com/NemoAlex/PicTrim/releases/download/' + release.tagName + '/' + name + '"'
  })
writeFileSync(output + '/index.html', html)
