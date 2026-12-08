// Llamadas al programa (Rust). Fuera de Tauri (la interfaz abierta en el navegador para las capturas)
// responde con datos de muestra de mock.ts; dentro de la app nunca se usan.
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { inTauri } from './window'
import { mock } from './mock'
import { rememberTaskName } from './tasks'

export type JavaMode = 'auto' | 'manual'
export type DiscordStatus = 'off' | 'unconfigured' | 'waiting' | 'connected'

export type SettingsView = {
  dataDir: string
  defaultDataDir: string
  customDataDir: boolean
  javaMode: JavaMode
  javaPath: string | null
  javaAutoAvailable: boolean
  discord: boolean
  discordStatus: DiscordStatus
  memory: Memory
  tasksRunning: boolean
}

/** Memoria del juego: «auto» en Ajustes es la que sugiere Mojang; en una instancia, la de Ajustes. */
export type Memory = { mode: 'auto' } | { mode: 'fixed'; mb: number }
export type Resolution = { width: number; height: number }
export type InstanceOptions = {
  memory: Memory
  javaPath: string | null
  jvmArgs: string
  resolution: Resolution | null
}
export type LoaderKind = 'fabric' | 'quilt' | 'forge' | 'neoforge'
/** El loader de una instancia. En Forge, `version` es la completa de su repositorio («1.21.4-54.1.22»). */
export type LoaderRef = { kind: LoaderKind; version: string }
/** `name`: la versión que se muestra (en Forge, sin la de Minecraft). */
export type LoaderView = LoaderRef & { name: string }
export type LoaderVersion = { id: string; name: string; stable: boolean; recommended: boolean }
export type LoaderVersions = { source: 'online' | 'cached'; versions: LoaderVersion[] }
export type LoaderRow = LoaderView & { id: string; minecraft: string; usedBy: number }

export type Instance = InstanceOptions & {
  id: string
  name: string
  version: string
  versionInstalled: boolean
  /** Sin loader: Vanilla. */
  loader: LoaderView | null
  loaderInstalled: boolean
  /** Carpeta con la que se abre (la del loader o la de Mojang); las descargas de un loader llevan este nombre. */
  profileId: string
  gameDirEmpty: boolean
  created: number
  selected: boolean
  autoMemoryMb: number | null
  gameDir: string
}

export type VersionKind = 'release' | 'snapshot' | 'old_beta' | 'old_alpha' | 'other'
export type VersionRow = { id: string; kind: VersionKind; releaseTime: string; installed: boolean; usedBy: number }
export type VersionList = {
  source: 'online' | 'cached' | 'offline'
  latestRelease: string | null
  latestSnapshot: string | null
  versions: VersionRow[]
}

export type JavaState = 'ready' | 'missing' | 'unavailable' | 'manual_ok' | 'manual_newer' | 'manual_older' | 'manual_broken'
export type JavaNeed = {
  component: string
  major: number
  state: JavaState
  offerSize: number | null
  offerVersion: string | null
  manualMajor: number | null
}

export type TaskEvent = {
  id: number
  kind: 'version' | 'java' | 'loader'
  target: string
  state: 'running' | 'done' | 'failed' | 'cancelled'
  phase: 'metadata' | 'files' | 'processing' | 'finishing'
  doneFiles: number
  totalFiles: number
  doneBytes: number
  totalBytes: number
  error: string | null
}

export type Probe = { version: string; major: number }
export type Activity = { details: string; state?: string; buttonLabel: string }

/** Error de un comando: solo un código que se traduce en pantalla (errors.<código>). */
export type CmdError = { code: string }
export const errorCode = (e: unknown): string =>
  typeof e === 'object' && e !== null && 'code' in e ? String((e as CmdError).code) : 'internal'

const call = <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
  inTauri ? invoke<T>(cmd, args) : mock<T>(cmd, args)

export const api = {
  settings: () => call<SettingsView>('settings_get'),
  setDataDir: (path: string | null) => call<SettingsView>('settings_set_data_dir', { path }),
  setJava: (mode: JavaMode, path: string | null) => call<SettingsView>('settings_set_java', { mode, path }),
  setDiscord: (on: boolean) => call<SettingsView>('settings_set_discord', { on }),
  probeJava: (path: string) => call<Probe>('java_probe', { path }),
  openDataDir: () => call<void>('open_data_dir'),
  setActivity: (activity: Activity) => call<void>('discord_set_activity', { activity }),
  versions: () => call<VersionList>('versions_list'),
  versionJava: (id: string) => call<JavaNeed>('version_java', { id }),
  installVersion: (id: string) => call<number>('version_install', { id }),
  removeVersion: (id: string) => call<void>('version_remove', { id }),
  installJava: (component: string) => call<number>('java_install', { component }),
  cancelTask: (id: number) => call<void>('task_cancel', { id }),
  setMemory: (memory: Memory) => call<SettingsView>('settings_set_memory', { memory }),
  instances: () => call<Instance[]>('instances_list'),
  createInstance: (name: string, version: string, loader: LoaderRef | null) => call<Instance>('instance_create', { name, version, loader }),
  setInstanceLoader: (id: string, loader: LoaderRef | null) => call<Instance>('instance_set_loader', { id, loader }),
  loaderVersions: (kind: LoaderKind, mc: string) => call<LoaderVersions>('loader_versions', { kind, mc }),
  installLoader: (mc: string, loader: LoaderRef) => call<number>('loader_install', { mc, loader }),
  installedLoaders: () => call<LoaderRow[]>('loaders_installed'),
  removeLoader: (id: string) => call<void>('loader_remove', { id }),
  selectInstance: (id: string | null) => call<void>('instance_select', { id }),
  renameInstance: (id: string, name: string) => call<Instance>('instance_rename', { id, name }),
  setInstanceOptions: (id: string, options: InstanceOptions) => call<Instance>('instance_set_options', { id, options }),
  duplicateInstance: (id: string, name: string) => call<Instance>('instance_duplicate', { id, name }),
  deleteInstance: (id: string) => call<void>('instance_delete', { id }),
  openInstanceDir: (id: string) => call<void>('instance_open_dir', { id }),
}

export function onTask(cb: (e: TaskEvent) => void): () => void {
  if (!inTauri) return mockTasks(cb)
  let stop: (() => void) | undefined
  let alive = true
  listen<TaskEvent>('task', e => cb(e.payload)).then(u => { if (alive) stop = u; else u() })
  return () => { alive = false; stop?.() }
}

export function onDiscordStatus(cb: (s: DiscordStatus) => void): () => void {
  if (!inTauri) return () => {}
  let stop: (() => void) | undefined
  let alive = true
  listen<DiscordStatus>('discord-status', e => cb(e.payload)).then(u => { if (alive) stop = u; else u() })
  return () => { alive = false; stop?.() }
}

/** Elegir carpeta o archivo con la ventana del sistema. `null` si la persona cancela. */
export async function pickPath(opts: { directory: boolean; title: string }): Promise<string | null> {
  if (!inTauri) return null
  const { open } = await import('@tauri-apps/plugin-dialog')
  const r = await open({ directory: opts.directory, multiple: false, title: opts.title })
  return typeof r === 'string' ? r : null
}

/** Abre un enlace en el navegador del sistema. */
export async function openUrl(url: string) {
  if (!inTauri) { window.open(url, '_blank', 'noopener'); return }
  const { openUrl: open } = await import('@tauri-apps/plugin-opener')
  await open(url)
}

// En el navegador, la muestra deja una descarga en curso para ver el panel de descargas.
function mockTasks(cb: (e: TaskEvent) => void): () => void {
  if (new URLSearchParams(location.search).get('demo') !== 'downloads') return () => {}
  const t = setTimeout(() => {
    cb({ id: 1, kind: 'version', target: '1.21.4', state: 'running', phase: 'files', doneFiles: 2140, totalFiles: 3920, doneBytes: 312_000_000, totalBytes: 701_000_000, error: null })
    cb({ id: 2, kind: 'java', target: 'java-runtime-delta', state: 'failed', phase: 'files', doneFiles: 0, totalFiles: 0, doneBytes: 0, totalBytes: 0, error: 'network' })
    rememberTaskName(3, 'Forge 14.23.5.2859 · Minecraft 1.12.2')
    cb({ id: 3, kind: 'loader', target: 'forge-1.12.2-14.23.5.2859', state: 'running', phase: 'processing', doneFiles: 0, totalFiles: 0, doneBytes: 0, totalBytes: 0, error: null })
  }, 50)
  return () => clearTimeout(t)
}
