import { lazy, Suspense } from 'react'
import { Header } from './sections/Header'
import { Hero } from './sections/Hero'
import { Features } from './sections/Features'
import { Streamers } from './sections/Streamers'
import { Account } from './sections/Account'
import { Footer } from './sections/Footer'
import { Legal, type LegalKind } from './sections/Legal'
import { Docs } from './sections/Docs'
import { Download } from './sections/Download'
import { DecatronReturn } from './sections/DecatronReturn'

// El panel /admin se carga aparte: la portada no descarga su código.
const AdminApp = lazy(() => import('./admin/AdminApp'))

// Rutas: nginx devuelve index.html para cualquier ruta y aquí se elige la página.
const ROUTES: Record<string, LegalKind> = {
  '/privacidad': 'privacy',
  '/privacy': 'privacy',
  '/terminos': 'terms',
  '/terms': 'terms',
}

const DOCS = new Set(['/documentacion', '/docs'])
/** A donde vuelve decatron.net al entrar desde la app (dirección registrada en el bot: no cambiarla sola). */
const DECATRON_RETURN = '/auth/decatron'
const DOWNLOAD = new Set(['/descargar', '/download'])

export function App() {
  if (/^\/admin(\/|$)/.test(window.location.pathname)) {
    return <Suspense fallback={null}><AdminApp /></Suspense>
  }
  const path = window.location.pathname.replace(/\/+$/, '')
  const legal = ROUTES[path]
  return (
    <div className="page">
      <Header />
      <main>
        {path === DECATRON_RETURN ? <DecatronReturn /> : DOCS.has(path) ? <Docs /> : DOWNLOAD.has(path) ? <Download /> : legal ? <Legal kind={legal} /> : (
          <>
            <Hero />
            <Features />
            <Streamers />
            <Account />
          </>
        )}
      </main>
      <Footer />
    </div>
  )
}
