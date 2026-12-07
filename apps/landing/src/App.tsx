import { Header } from './sections/Header'
import { Hero } from './sections/Hero'
import { Features } from './sections/Features'
import { Streamers } from './sections/Streamers'
import { Account } from './sections/Account'
import { Footer } from './sections/Footer'

// Portada (propuesta D del lienzo): estructura de A, colores grafito de B, acento violeta.
export function App() {
  return (
    <div className="page">
      <Header />
      <main>
        <Hero />
        <Features />
        <Streamers />
        <Account />
      </main>
      <Footer />
    </div>
  )
}
