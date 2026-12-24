// It loads in the head, so the page is never drawn in the wrong theme first.
const root = document.documentElement
try {
  root.dataset.theme = localStorage.getItem('everfall.theme') === 'dark' ? 'dark' : 'paper'
} catch {
  root.dataset.theme = 'paper' // Storage can be turned off.
}

addEventListener('DOMContentLoaded', () => {
  const button = document.querySelector('#theme')
  const show = () => button.setAttribute('aria-pressed', String(root.dataset.theme === 'dark'))
  button.hidden = false
  show()
  button.addEventListener('click', () => {
    root.dataset.theme = root.dataset.theme === 'dark' ? 'paper' : 'dark'
    show()
    try {
      localStorage.setItem('everfall.theme', root.dataset.theme)
    } catch {
      // The choice lasts until the next page.
    }
  })

  addEventListener('keydown', event => {
    if (event.key !== '/' || event.ctrlKey || event.metaKey || event.target.closest('input')) return
    event.preventDefault()
    document.querySelector('#search').select()
  })
})