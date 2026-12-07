// Tema claro/oscuro compartido por la web y el panel. Oscuro por defecto; index.html
// aplica el guardado antes del primer pintado.
export type Theme = 'dark' | 'light'

export function currentTheme(): Theme {
  return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark'
}

export function applyTheme(next: Theme) {
  if (next === 'light') document.documentElement.dataset.theme = 'light'
  else delete document.documentElement.dataset.theme
  try { localStorage.setItem('theme', next) } catch { /* ignorar */ }
}
