// Instancias y ajustes compartidos por Inicio, Instancias y el panel derecho.
import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from 'react'
import { api, type Instance } from './api'
import type { ImportRequest } from './import'
import { useTasks } from './tasks'

/** ¿Se está instalando lo que usa la instancia (Minecraft o su loader)? */
export function useInstalling() {
  const tasks = useTasks()
  return (i: Instance) =>
    tasks.byTarget('version', i.version)?.state === 'running' || (i.loader !== null && tasks.byTarget('loader', i.profileId)?.state === 'running')
}

/** Lista para jugar: Minecraft y su loader instalados. */
export const isReady = (i: Instance) => i.versionInstalled && i.loaderInstalled

type Store = {
  instances: Instance[] | null
  selected: Instance | undefined
  reload: () => void
  /** Instancia que se abre al entrar a «Instancias» (por ejemplo desde Inicio). */
  focus: string | null
  setFocus: (id: string | null) => void
  /** Ventana de importar abierta (desde Instancias, Explorar o al soltar un archivo sobre la ventana). */
  importing: ImportRequest | null
  setImporting: (r: ImportRequest | null) => void
}

const Ctx = createContext<Store>({ instances: null, selected: undefined, reload: () => {}, focus: null, setFocus: () => {}, importing: null, setImporting: () => {} })

export function StoreProvider({ children }: { children: ReactNode }) {
  const [instances, setInstances] = useState<Instance[] | null>(null)
  const [focus, setFocus] = useState<string | null>(null)
  const [importing, setImporting] = useState<ImportRequest | null>(null)
  const tasks = useTasks()
  const reload = useCallback(() => { api.instances().then(setInstances).catch(() => setInstances([])) }, [])
  // Al terminar una descarga cambia si la versión de cada instancia está instalada.
  useEffect(reload, [reload, tasks.finished])
  const value: Store = { instances, selected: instances?.find(i => i.selected), reload, focus, setFocus, importing, setImporting }
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>
}

export const useStore = () => useContext(Ctx)

/** 4096 → «4 GB», 1536 → «1,5 GB». */
export function formatMb(mb: number, lang: string): string {
  return `${new Intl.NumberFormat(lang, { maximumFractionDigits: 1 }).format(mb / 1024)} GB`
}
