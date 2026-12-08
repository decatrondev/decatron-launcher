// Descargas en curso, para el panel de la derecha y la lista de versiones.
import { createContext, useContext, useEffect, useState, type ReactNode } from 'react'
import { onTask, type TaskEvent } from './api'

type Tasks = {
  list: TaskEvent[]
  byTarget: (kind: TaskEvent['kind'], target: string) => TaskEvent | undefined
  dismiss: (id: number) => void
  /** Cambia cada vez que termina una tarea: las vistas lo usan para recargar. */
  finished: number
}

const Ctx = createContext<Tasks>({ list: [], byTarget: () => undefined, dismiss: () => {}, finished: 0 })

/** Lo terminado bien se quita solo a los pocos segundos; lo que falló queda hasta que se cierra. */
const DONE_MS = 5000

export function TasksProvider({ children }: { children: ReactNode }) {
  const [list, setList] = useState<TaskEvent[]>([])
  const [finished, setFinished] = useState(0)

  useEffect(() => onTask(e => {
    setList(l => [...l.filter(t => t.id !== e.id), e].sort((a, b) => a.id - b.id))
    if (e.state !== 'running') {
      setFinished(n => n + 1)
      if (e.state === 'done' || e.state === 'cancelled') {
        setTimeout(() => setList(l => l.filter(t => t.id !== e.id || t.state === 'running')), DONE_MS)
      }
    }
  }), [])

  const value: Tasks = {
    list,
    finished,
    byTarget: (kind, target) => [...list].reverse().find(t => t.kind === kind && t.target === target),
    dismiss: id => setList(l => l.filter(t => t.id !== id)),
  }
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>
}

export const useTasks = () => useContext(Ctx)

/** 701000000 → «701 MB». */
export function formatBytes(n: number, lang: string): string {
  const units = ['B', 'KB', 'MB', 'GB']
  let i = 0
  let v = n
  while (v >= 1000 && i < units.length - 1) { v /= 1000; i++ }
  return `${new Intl.NumberFormat(lang, { maximumFractionDigits: v < 10 && i > 0 ? 1 : 0 }).format(v)} ${units[i]}`
}

/** «java-runtime-delta» con su número de Java, para mostrar «Java 21». */
export const javaLabel = (major: number | null | undefined) => (major ? `Java ${major}` : 'Java')

// Qué número de Java es cada paquete de Mojang, para mostrar «Java 21» en las descargas.
const javaMajors = new Map<string, number>()
export const rememberJava = (component: string, major: number) => { javaMajors.set(component, major) }
export const javaMajor = (component: string) => javaMajors.get(component)

// Nombre en pantalla de una tarea de loader («Fabric 0.16.10 · Minecraft 1.21.4»), por número de tarea.
const taskNames = new Map<number, string>()
export const rememberTaskName = (id: number, name: string) => { taskNames.set(id, name) }
export const taskName = (id: number) => taskNames.get(id)
