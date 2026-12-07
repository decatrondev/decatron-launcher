import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '@launcher/ui/fonts.css'
import '@launcher/ui/tokens.css'
import './styles.css'
import './i18n'
import { App } from './App'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
