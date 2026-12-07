import { Header } from './sections/Header'
import { Hero } from './sections/Hero'
import { Features } from './sections/Features'
import { Streamers } from './sections/Streamers'
import { Account } from './sections/Account'
import { Footer } from './sections/Footer'
import { Legal, type LegalKind } from './sections/Legal'

// Rutas: nginx devuelve index.html para cualquier ruta y aquí se elige la página.
const ROUTES: Record<string, LegalKind> = {
  '/privacidad': 'privacy',
  '/privacy': 'privacy',
  '/terminos': 'terms',
  '/terms': 'terms',
}

export function App() {
  const legal = ROUTES[window.location.pathname.replace(/\/+$/, '')]
  return (
    <div className="page">
      <Header />
      <main>
        {legal ? <Legal kind={legal} /> : (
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
