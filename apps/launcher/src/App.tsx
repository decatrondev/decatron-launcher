import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api } from './api'
import { TasksProvider } from './tasks'
import { StoreProvider } from './store'
import { TitleBar } from './shell/TitleBar'
import { NavRail } from './shell/NavRail'
import { SidePanel } from './shell/SidePanel'
import { Home } from './views/Home'
import { Instances } from './views/Instances'
import { Explore } from './views/Explore'
import { Accounts } from './views/Accounts'
import { Settings } from './views/Settings'

export type View = 'home' | 'instances' | 'explore' | 'accounts' | 'settings'

/** Diseño F: barra de iconos, barra de título propia, vista al centro y panel fijo a la derecha. */
export function App() {
  const [view, setView] = useState<View>('home')
  const { t, i18n } = useTranslation()

  // Presencia en Discord: textos en el idioma elegido. Al jugar (fase L7) dirá instancia, versión y tiempo.
  useEffect(() => {
    api.setActivity({ details: t('discord.inLauncher'), buttonLabel: t('discord.button') }).catch(() => {})
  }, [t, i18n.language])

  return (
    <TasksProvider>
    <StoreProvider>
    <div className="app">
      <NavRail view={view} onGo={setView} />
      <div className="app-body">
        <TitleBar />
        <div className="app-content">
          <main className="main">
            {view === 'home' && <Home onGo={setView} />}
            {view === 'instances' && <Instances />}
            {view === 'explore' && <Explore />}
            {view === 'accounts' && <Accounts />}
            {view === 'settings' && <Settings />}
          </main>
          <SidePanel onGo={setView} />
        </div>
      </div>
    </div>
    </StoreProvider>
    </TasksProvider>
  )
}
