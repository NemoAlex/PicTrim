const language = document.querySelector('#lang')
const dialog = document.querySelector('dialog')
const translations = JSON.parse(document.querySelector('#translations').textContent)
const locales = Object.keys(translations)
for (const locale of locales) {
  const option = new Option(translations[locale].name, locale)
  option.lang = locale
  language.add(option)
}

function matchLocale(value) {
  const code = value?.toLowerCase().split('-')[0]
  return locales.find(locale => locale.split('-')[0] === code)
}

function render(locale) {
  const text = translations[locale]
  language.value = locale
  language.setAttribute('aria-label', text.language)
  document.querySelector('#current').textContent = text.name
  document.documentElement.lang = locale
  document.title = 'PicTrim · ' + text.title
  document.querySelector('meta[name="description"]').content = text.intro
  for (const element of document.querySelectorAll('[data-text]')) {
    element.textContent = text[element.dataset.text]
  }
  document.querySelector('#screen').src = 'pictrim-screenshot-' + locale + '.png'
  document.querySelector('#close').setAttribute('aria-label', text.close)
}

const requested = new URLSearchParams(location.search).get('lang')
render(matchLocale(requested) || navigator.languages.map(matchLocale).find(Boolean) || 'en')
language.onchange = () => {
  const url = new URL(location.href)
  url.searchParams.set('lang', language.value)
  if (location.protocol !== 'file:') history.replaceState(null, '', url)
  render(language.value)
}

document.querySelectorAll('[data-download]').forEach(button => {
  button.onclick = () => dialog.showModal()
})
document.querySelector('#close').onclick = () => dialog.close()
dialog.onclick = event => {
  if (event.target === dialog && !dialog.matches(':hover')) dialog.close()
}
