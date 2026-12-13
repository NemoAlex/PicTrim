const language = document.querySelector('#lang')
const dialog = document.querySelector('dialog')
const title = document.title
const translations = [...document.querySelectorAll('[data-zh]')].map(element => ({
  element, english: element.innerHTML
}))

function render(chinese) {
  document.documentElement.lang = chinese ? 'zh-CN' : 'en'
  document.title = chinese ? 'PicTrim · macOS 和 Windows 图片批处理工具' : title
  for (const {element, english} of translations) {
    element.innerHTML = chinese ? element.dataset.zh : english
  }
  document.querySelector('#screen').src = chinese ? 'pictrim-screenshot-zh-CN.png' : 'pictrim-screenshot-en.png'
  document.querySelector('#close').ariaLabel = chinese ? '关闭' : 'Close'
}

const url = new URL(location.href)
render((url.searchParams.get('lang') || navigator.language).startsWith('zh'))
language.onclick = () => {
  const chinese = document.documentElement.lang === 'en'
  url.searchParams.set('lang', chinese ? 'zh' : 'en')
  url.hash = location.hash
  history.replaceState(null, '', url)
  render(chinese)
}
document.querySelectorAll('[data-download]').forEach(button => {
  button.onclick = () => dialog.showModal()
})
document.querySelector('#close').onclick = () => dialog.close()
dialog.onclick = event => {
  if (event.target === dialog && !dialog.matches(':hover')) dialog.close()
}
