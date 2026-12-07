import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '@launcher/ui/fonts.css'
import '@launcher/ui/tokens.css'
import '@launcher/ui/components.css'
import './styles.css'
import './i18n'
import { watchSystemTheme } from './theme'
import { App } from './App'

watchSystemTheme()

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
