// Tema: «system» sigue el modo del equipo; «light» y «dark» lo fijan. Se guarda en el equipo.
// index.html aplica el guardado antes del primer pintado para que no parpadee.
export type ThemePref = 'system' | 'light' | 'dark'

const media = () => window.matchMedia('(prefers-color-scheme: light)')

export function themePref(): ThemePref {
  try {
    const t = localStorage.getItem('theme')
    if (t === 'light' || t === 'dark') return t
  } catch { /* ignorar */ }
  return 'system'
}

function paint(pref: ThemePref) {
  const light = pref === 'light' || (pref === 'system' && media().matches)
  if (light) document.documentElement.dataset.theme = 'light'
  else delete document.documentElement.dataset.theme
}

export function setThemePref(pref: ThemePref) {
  try { localStorage.setItem('theme', pref) } catch { /* ignorar */ }
  paint(pref)
}

/** Si el equipo cambia de claro a oscuro con la app abierta, se repinta (solo en «system»). */
export function watchSystemTheme() {
  paint(themePref())
  media().addEventListener('change', () => { if (themePref() === 'system') paint('system') })
}
