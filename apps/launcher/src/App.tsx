import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api, onFileDrop } from './api'
import { demoImport } from './mock'
import { inTauri } from './window'
import { TasksProvider } from './tasks'
import { StoreProvider, useStore } from './store'
import { AccountsProvider } from './accounts'
import { GamesProvider, useGames } from './games'
import { UpdatesProvider } from './updates'
import { Reminders } from './reminders'
import { loaderText } from './loaders'
import { ImportModal } from './import'
import { TitleBar } from './shell/TitleBar'
import { NavRail } from './shell/NavRail'
import { SidePanel } from './shell/SidePanel'
import { Home } from './views/Home'
import { Instances } from './views/Instances'
import { Explore } from './views/Explore'
import { Series } from './views/Series'
import { Accounts } from './views/Accounts'
import { Settings } from './views/Settings'

export type View = 'home' | 'instances' | 'explore' | 'series' | 'accounts' | 'settings'

/** Diseño F: barra de iconos, barra de título propia, vista al centro y panel fijo a la derecha. */
export function App() {
  const [view, setView] = useState<View>('home')

  return (
    <TasksProvider>
    <StoreProvider>
    <AccountsProvider>
    <GamesProvider>
    <UpdatesProvider>
    <Presence />
    <Importer onGo={setView} />
    <div className="app">
      <NavRail view={view} onGo={setView} />
      <div className="app-body">
        <TitleBar />
        <Reminders onSeries={() => setView('series')} />
        <div className="app-content">
          <main className="main">
            {view === 'home' && <Home onGo={setView} />}
            {view === 'instances' && <Instances onGo={setView} />}
            {view === 'explore' && <Explore onGo={setView} />}
            {view === 'series' && <Series onGo={setView} />}
            {view === 'accounts' && <Accounts />}
            {view === 'settings' && <Settings />}
          </main>
          <SidePanel onGo={setView} />
        </div>
      </div>
    </div>
    </UpdatesProvider>
    </GamesProvider>
    </AccountsProvider>
    </StoreProvider>
    </TasksProvider>
  )
}

/** Ventana de importar (una sola para toda la app) y archivos soltados sobre la ventana. */
function Importer({ onGo }: { onGo: (v: View) => void }) {
  const { importing, setImporting, setFocus } = useStore()
  useEffect(() => onFileDrop(paths => { if (paths[0]) setImporting({ path: paths[0] }) }), [setImporting])
  // Solo en la muestra del navegador (capturas).
  useEffect(() => { const d = inTauri ? null : demoImport(); if (d) setImporting(d) }, [setImporting])
  if (!importing) return null
  // Cada pedido nuevo (otro archivo soltado) arma la ventana de cero.
  return <ImportModal key={JSON.stringify(importing)} request={importing} onClose={() => setImporting(null)}
    onShow={id => { setImporting(null); setFocus(id); onGo('instances') }} />
}

/** Presencia en Discord, en el idioma elegido: jugando (con el tiempo de la partida) o en el launcher,
 *  con la instancia (nombre, versión y loader). */
function Presence() {
  const { t, i18n } = useTranslation()
  const { instances, selected } = useStore()
  const { games } = useGames()
  // Con varias abiertas, la última.
  const game = games.filter(g => g.state === 'running').sort((a, b) => b.startedAt - a.startedAt)[0]
  const shown = game ? instances?.find(i => i.id === game.id) : selected
  const state = shown
    ? t('discord.instance', { name: shown.name, version: shown.version, loader: loaderText(t, shown.loader) })
    : undefined
  const details = t(game ? 'discord.playing' : 'discord.inLauncher')
  const start = game?.startedAt
  useEffect(() => {
    api.setActivity({ details, state, start, buttonLabel: t('discord.button') }).catch(() => {})
  }, [t, i18n.language, details, state, start])
  return null
}
