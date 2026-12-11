import { createRoot } from 'react-dom/client'
import '@launcher/ui/fonts.css'
import '@launcher/ui/tokens.css'
import '@launcher/ui/components.css'
import './styles.css'
import { applySystemLang } from './i18n'
import { api, onProgress, type Progress } from './api'
import { App } from './App'

// El tema sigue al del equipo.
const light = matchMedia('(prefers-color-scheme: light)')
const paint = () => { if (light.matches) document.documentElement.dataset.theme = 'light'; else delete document.documentElement.dataset.theme }
paint()
light.addEventListener('change', paint)

let report: (p: Progress) => void = () => {}
await onProgress(p => report(p))
const info = await api.info()
applySystemLang(info.lang)

createRoot(document.getElementById('root')!).render(<App info={info} subscribe={f => { report = f }} />)
// La ventana se muestra ya pintada.
requestAnimationFrame(() => { api.ready() })
