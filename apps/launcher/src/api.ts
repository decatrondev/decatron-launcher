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
  minimizeOnPlay: boolean
  seriesNotices: boolean
  /** Series de las que no quiere avisos. */
  mutedSeries: string[]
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

// Mods, paquetes de recursos y shaders (L4 y L11)
export type ContentKind = 'mod' | 'resourcepack' | 'shader'
export type ModSort = 'relevance' | 'downloads' | 'updated' | 'newest'
export type ModHit = {
  project_id: string; slug: string; title: string; description: string; author: string
  downloads: number; icon_url: string | null; display_categories: string[]; date_modified: string
}
export type ModSearch = { hits: ModHit[]; total_hits: number; offset: number }
export type ModVersionRow = { id: string; versionNumber: string; versionType: 'release' | 'beta' | 'alpha'; date: string }
export type PlanItem = {
  kind: ContentKind
  projectId: string; title: string; iconUrl: string | null; versionId: string; versionNumber: string
  versionType: string; size: number; dependency: boolean
  /** Es del mod de shaders que falta: se instala solo si la persona acepta. */
  shaderMod: boolean
}
/** El mod que hace falta para ver shaders (Iris u Oculus) y cómo está en la instancia. */
export type ShaderNeed = { project: string; name: string; state: 'ready' | 'off' | 'missing' | 'unavailable' }
export type PacksInfo = { canEnable: boolean; shaderMod: ShaderNeed | null }
export type WantedVersion = { versionId: string; kind: ContentKind }
export type InstallPlan = { items: PlanItem[]; missing: string[]; conflicts: string[]; shaderMod: ShaderNeed | null }
export type ModRow = {
  file: string; enabled: boolean; size: number; source: 'modrinth' | 'manual' | 'unknown'
  projectId: string | null; slug: string | null; title: string | null; iconUrl: string | null
  versionId: string | null; versionNumber: string | null; versionType: string | null; fits: boolean | null
}
export type ModUpdate = { file: string; versionId: string; versionNumber: string }
// Importar (L6)
export type PackOrigin = { source: 'modrinth' | 'mmc' | 'decatron'; name: string; version?: string; projectId?: string; versionId?: string }
export type BlockReason = 'bad_path' | 'host' | 'no_hash'
export type ImportPreview = {
  path: string
  kind: 'mrpack' | 'mmc'
  name: string
  packVersion: string | null
  summary: string | null
  minecraft: string
  loader: LoaderView | null
  /** El loader que pide no se encontró: código traducible (no se puede importar así). */
  loaderError: string | null
  loaderWanted: string | null
  files: number
  downloadSize: number
  optional: { path: string; size: number }[]
  blocked: { path: string; reason: BlockReason }[]
  unknown: string[]
  unsupported: string[]
  dropped: ('memory' | 'jvm_args' | 'java_path')[]
  copyFiles: number
  copyBytes: number
  skipped: number
  memory: Memory
  jvmArgs: string
  resolution: Resolution | null
  projectId: string | null
  versionId: string | null
}
export type ImportStarted = { task: number; folder: string }
export type PackVersionRow = {
  id: string; versionNumber: string; versionType: 'release' | 'beta' | 'alpha'; date: string; gameVersions: string[]; loaders: string[]
}

// Actualizar un modpack (L12)
export type PackUpdates = { /** Modrinth ya no tiene la versión instalada. */ gone: boolean; versions: PackVersionRow[]; suggested: string | null }
export type PackChange = { title: string | null; from: string | null; to: string | null }
export type PackUpdatePreview = {
  minecraft: string
  loader: LoaderView | null; loaderError: string | null; loaderWanted: string | null
  updated: PackChange[]; added: PackChange[]; removed: PackChange[]
  /** Del pack, pero la persona los había quitado: no vuelven. */
  leftOut: PackChange[]
  optional: { path: string; size: number }[]
  blocked: { path: string; reason: BlockReason }[]
  settings: number
  /** Archivos que cambió la persona (o el juego): se guardan aparte. */
  saved: string[]
  own: number
  unfit: string[]
  downloadSize: number
  instanceSize: number
}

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
  /** De qué modpack o programa se importó. */
  pack: PackOrigin | null
  /** La serie para la que se preparó: ella decide la versión y los mods. */
  series: { code: string; name: string } | null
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
  kind: 'version' | 'java' | 'loader' | 'mod' | 'import'
  target: string
  state: 'running' | 'done' | 'failed' | 'cancelled'
  phase: 'metadata' | 'files' | 'processing' | 'finishing'
  doneFiles: number
  totalFiles: number
  doneBytes: number
  totalBytes: number
  error: string | null
}

// Cuentas (L7)
export type Account = { id: string; name: string; skin: string | null; active: boolean; /** Por qué no se puede usar. */ problem: string | null }
/** Cuenta de Decatron: una sola y opcional. */
export type DecatronAccount = { name: string; login: string; avatar: string | null; problem: string | null }
export type AccountsView = { accounts: Account[]; decatron: DecatronAccount | null; storage: 'vault' | 'file' | null; problem: 'vault_locked' | 'accounts_lost' | 'disk' | null }
// Series de Decatron (S2b)
export type SeriesHost = { login: string; displayName: string; platform: 'twitch' | 'kick' | 'other' }
export type SeriesStatus = 'draft' | 'open' | 'closed' | 'ended'
export type SeriesMine = 'pending' | 'accepted' | 'rejected' | 'removed'
export type SeriesCard = {
  code: string; name: string; imageUrl: string | null; logoUrl: string | null; status: SeriesStatus; maxPlayers: number; accepted: number
  mcVersion: string; loader: 'vanilla' | LoaderKind; packTitle: string | null; startsAt: string | null; endsAt: string | null
  host: SeriesHost; me: SeriesMine | null
}
/** Un evento que está por empezar. En `text` faltan los minutos y la hora. */
export type Reminder = { id: string; code: string; series: string; title: string; startsAt: string; text: { es: string; en: string } }
export type SeriesList = { mine: SeriesCard[]; open: SeriesCard[] }
export type SeriesLinkKind = 'twitch' | 'kick' | 'youtube' | 'discord' | 'tiktok' | 'instagram' | 'x' | 'web'
export type SeriesLink = { kind: SeriesLinkKind; url: string }
export type SeriesNews = { id: number; title: string; body: string; imageUrl: string | null; pinned: boolean; createdAt: string }
/** Una fecha del calendario. «date» es el día que tocaba, aunque se haya movido. */
export type SeriesEvent = { eventId: number; date: string; title: string; note: string; startsAt: string; endsAt: string | null; weekly: boolean; canceled: boolean; moved: boolean }
/** Una versión del modpack que subió el streamer. */
export type OwnPack = { id: number; number: number; name: string; note: string; mcVersion: string; loader: string; size: number; blocking: number; testedAt: string | null }
/** Sin página, `url` va vacía. */
export type SeriesSponsor = { name: string; url: string; logo: string | null }
export type SeriesDetail = {
  series: Omit<SeriesCard, 'me'> & {
    description: string; bannerUrl: string | null; backgroundUrl: string | null; accent: string | null; links: SeriesLink[]; news: SeriesNews[]; events: SeriesEvent[]; /** Cuánto antes avisa el launcher; sin valor, el streamer no lo encendió. */ noticeMinutes: number | null; sponsors: SeriesSponsor[]; packProjectId: string | null; packVersionId: string | null; packVersionName: string | null; ownPack: OwnPack | null; ownDraft: OwnPack | null
    rules: string; question: string
    requirement: { mode: 'everyone' | 'followers' | 'subscribers' | 'vip' | 'mods' | 'list'; minSubTier: number; minFollowDays: number; approval: 'manual' | 'auto' }
  }
  me: { isOwner: boolean; blocked: boolean; status: SeriesMine | null; mcName: string | null; mcUuid: string | null; canPlay: boolean; hasAddress: boolean }
}
export type LoginMethod = 'browser' | 'code'
export type LoginStep =
  | { step: 'browser'; url: string }
  | { step: 'code'; userCode: string; url: string; minutes: number }
  | { step: 'checking' }

// Actualizaciones (L8)
export type UpdateChannel = 'estable' | 'pruebas'
export type UpdateView = {
  stage: 'disabled' | 'idle' | 'available' | 'checking' | 'downloading' | 'ready' | 'applying'
  channel: UpdateChannel; current: string; version: string | null; notes: { es: string; en: string } | null
  forced: boolean; percent: number; error: string | null; checkedAt: number | null; paused: string | null
  /** La instala y actualiza el sistema (Flatpak): el launcher solo avisa. */
  system: boolean
}

// Jugar (L7)
/** `startedAt`: segundos desde 1970. */
export type Game = { id: string; /** `look`: agregando lo que pide el aspecto de la serie. */ state: 'starting' | 'look' | 'running'; startedAt: number }
export type GameEnded = { id: string; how: 'closed' | 'stopped' | 'crashed'; code: number | null }

export type Probe = { version: string; major: number }
export type Activity = { details: string; state?: string; start?: number; buttonLabel: string }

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
  searchMods: (folder: string, kind: ContentKind, query: string, sort: ModSort, offset: number) => call<ModSearch>('mods_search', { folder, kind, query, sort, offset }),
  modVersions: (folder: string, kind: ContentKind, project: string) => call<ModVersionRow[]>('mod_versions', { folder, kind, project }),
  planMod: (folder: string, kind: ContentKind, project: string) => call<InstallPlan>('mod_plan', { folder, kind, project }),
  installMods: (folder: string, items: WantedVersion[]) => call<number>('mod_install', { folder, items }),
  listMods: (folder: string, kind: ContentKind) => call<ModRow[]>('mods_list', { folder, kind }),
  modUpdates: (folder: string, kind: ContentKind) => call<ModUpdate[]>('mods_updates', { folder, kind }),
  packsInfo: (folder: string, kind: ContentKind) => call<PacksInfo>('packs_info', { folder, kind }),
  movePack: (folder: string, file: string, up: boolean) => call<void>('pack_move', { folder, file, up }),
  setModEnabled: (folder: string, kind: ContentKind, file: string, enabled: boolean) => call<void>('mod_set_enabled', { folder, kind, file, enabled }),
  removeMod: (folder: string, kind: ContentKind, file: string) => call<void>('mod_remove', { folder, kind, file }),
  openModsDir: (folder: string, kind: ContentKind) => call<void>('mods_open_dir', { folder, kind }),
  inspectImport: (path: string) => call<ImportPreview>('import_inspect', { path }),
  startImport: (p: ImportPreview, name: string, optional: string[]) =>
    call<ImportStarted>('import_start', { path: p.path, name, optional, projectId: p.projectId, versionId: p.versionId }),
  searchPacks: (query: string, sort: ModSort, offset: number) => call<ModSearch>('modpacks_search', { query, sort, offset }),
  packVersions: (project: string) => call<PackVersionRow[]>('modpack_versions', { project }),
  fetchPack: (project: string, versionId: string | null) => call<ImportPreview>('modpack_fetch', { project, versionId }),
  packUpdates: (id: string) => call<PackUpdates>('pack_updates', { id }),
  previewPackUpdate: (id: string, versionId: string) => call<PackUpdatePreview>('pack_update_preview', { id, versionId }),
  /** `backup`: nombre de la copia completa que se hace antes (`null`: sin copia). */
  startPackUpdate: (id: string, versionId: string, optional: string[], backup: string | null) => call<number>('pack_update_start', { id, versionId, optional, backup }),
  selectInstance: (id: string | null) => call<void>('instance_select', { id }),
  renameInstance: (id: string, name: string) => call<Instance>('instance_rename', { id, name }),
  setInstanceOptions: (id: string, options: InstanceOptions) => call<Instance>('instance_set_options', { id, options }),
  duplicateInstance: (id: string, name: string) => call<Instance>('instance_duplicate', { id, name }),
  deleteInstance: (id: string) => call<void>('instance_delete', { id }),
  setMinimize: (on: boolean) => call<SettingsView>('settings_set_minimize', { on }),
  setSeriesNotices: (on: boolean) => call<SettingsView>('settings_set_series_notices', { on }),
  muteSeries: (code: string, muted: boolean) => call<SettingsView>('series_mute', { code, muted }),
  watchReminders: () => call<void>('reminders_watch'),
  /** El aviso del sistema; con el launcher delante no sale. */
  showReminder: (id: string, code: string, title: string, body: string) => call<void>('reminder_show', { id, code, title, body }),
  /** Responde cuando el juego ya está abierto (o falla). */
  /** `withoutServer`: la instancia es de una serie, pero se abrió sin entrar a su servidor (por qué). `withoutLook`: la última vez se cerró al abrir y esta va sin el aspecto de la serie. */
  play: (id: string) => call<{ withoutServer: string | null; withoutLook: boolean }>('play', { id }),
  stopGame: (id: string) => call<void>('game_stop', { id }),
  games: () => call<Game[]>('games_list'),
  gameLog: (id: string) => call<string>('game_log', { id }),
  accounts: () => call<AccountsView>('accounts_list'),
  checkAccounts: () => call<AccountsView>('accounts_check'),
  renewAccount: (id: string) => call<AccountsView>('account_renew', { id }),
  selectAccount: (id: string) => call<AccountsView>('account_select', { id }),
  removeAccount: (id: string) => call<AccountsView>('account_remove', { id }),
  /** Termina cuando la persona acaba de entrar (o cancela, o falla). */
  login: (method: LoginMethod, page: { doneTitle: string; failedTitle: string; body: string }) => call<AccountsView>('account_login', { method, page }),
  loginDecatron: (page: { doneTitle: string; failedTitle: string; body: string }) => call<AccountsView>('decatron_login', { page }),
  renewDecatron: () => call<AccountsView>('decatron_renew'),
  logoutDecatron: () => call<AccountsView>('decatron_logout'),
  series: () => call<SeriesList>('series_list'),
  /** `code`: el código o un enlace que termina en él. */
  getSeries: (code: string) => call<SeriesDetail>('series_get', { code }),
  joinSeries: (code: string, answer: string, acceptRules: boolean) => call<SeriesDetail>('series_join', { code, answer, acceptRules }),
  /** Crea o actualiza la instancia de la serie. Sin `task`, ya está hecha. */
  /** `draft`: el borrador del dueño, y cómo se llama su instancia. `accept`: la huella del archivo cuyos mods se aceptaron. */
  prepareSeries: (code: string, draft: string | null, accept: string | null) =>
    call<{ folder: string; task: number | null; blocked: { path: string; reason: BlockReason }[]; ask: { sha1: string; files: string[] } | null }>('series_prepare', { code, draft, accept }),
  leaveSeries: (code: string) => call<void>('series_leave', { code }),
  cancelLogin: () => call<void>('account_login_cancel'),
  update: () => call<UpdateView>('update_status'),
  checkUpdate: () => call<UpdateView>('update_check'),
  applyUpdate: () => call<UpdateView>('update_apply'),
  setUpdateChannel: (channel: UpdateChannel) => call<UpdateView>('update_set_channel', { channel }),
  /** La ventana ya se dibujó. */
  ready: () => call<void>('app_ready'),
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

function onEvent<T>(name: string, cb: (v: T) => void): () => void {
  if (!inTauri) {
    const h = (e: Event) => { if (name === 'game-ended') cb((e as CustomEvent<T>).detail) }
    window.addEventListener('mock-ended', h)
    return () => window.removeEventListener('mock-ended', h)
  }
  let stop: (() => void) | undefined
  let alive = true
  listen<T>(name, e => cb(e.payload)).then(u => { if (alive) stop = u; else u() })
  return () => { alive = false; stop?.() }
}

export const onReminder = (cb: (r: Reminder) => void) => onEvent<Reminder>('series-reminder', cb)
/** Se pulsó un aviso del sistema. */
export const onSeriesOpen = (cb: (code: string) => void) => onEvent<string>('series-open', cb)
export const onGames = (cb: (g: Game[]) => void) => onEvent<Game[]>('games', cb)
export const onGameEnded = (cb: (e: GameEnded) => void) => onEvent<GameEnded>('game-ended', cb)

/** En qué va el inicio de sesión. */
export function onLoginStep(cb: (s: LoginStep) => void): () => void {
  if (!inTauri) {
    const h = (e: Event) => cb((e as CustomEvent<LoginStep>).detail)
    window.addEventListener('mock-login', h)
    return () => window.removeEventListener('mock-login', h)
  }
  let stop: (() => void) | undefined
  let alive = true
  listen<LoginStep>('login', e => cb(e.payload)).then(u => { if (alive) stop = u; else u() })
  return () => { alive = false; stop?.() }
}

/** Elegir carpeta o archivo con la ventana del sistema. `null` si la persona cancela. */
export async function pickPath(opts: { directory: boolean; title: string; filters?: { name: string; extensions: string[] }[] }): Promise<string | null> {
  if (!inTauri) return null
  const { open } = await import('@tauri-apps/plugin-dialog')
  const r = await open({ directory: opts.directory, multiple: false, title: opts.title, filters: opts.filters })
  return typeof r === 'string' ? r : null
}

/** Archivos o carpetas soltados sobre la ventana (para importar). */
export function onFileDrop(cb: (paths: string[]) => void): () => void {
  if (!inTauri) return () => {}
  let stop: (() => void) | undefined
  let alive = true
  import('@tauri-apps/api/webview').then(({ getCurrentWebview }) =>
    getCurrentWebview().onDragDropEvent(e => { if (e.payload.type === 'drop') cb(e.payload.paths) }),
  ).then(u => { if (alive) stop = u; else u() })
  return () => { alive = false; stop?.() }
}

/** Abre un enlace en el navegador del sistema. */
export async function openUrl(url: string) {
  if (!inTauri) { window.open(url, '_blank', 'noopener'); return }
  const { openUrl: open } = await import('@tauri-apps/plugin-opener')
  await open(url)
}

// En el navegador, la muestra deja una descarga en curso para ver el panel de descargas.
function mockTasks(cb: (e: TaskEvent) => void): () => void {
  const fromMock = (e: Event) => cb((e as CustomEvent<TaskEvent>).detail)
  window.addEventListener('mock-task', fromMock)
  if (new URLSearchParams(location.search).get('demo') !== 'downloads') return () => window.removeEventListener('mock-task', fromMock)
  const t = setTimeout(() => {
    cb({ id: 1, kind: 'version', target: '1.21.4', state: 'running', phase: 'files', doneFiles: 2140, totalFiles: 3920, doneBytes: 312_000_000, totalBytes: 701_000_000, error: null })
    cb({ id: 2, kind: 'java', target: 'java-runtime-delta', state: 'failed', phase: 'files', doneFiles: 0, totalFiles: 0, doneBytes: 0, totalBytes: 0, error: 'network' })
    rememberTaskName(3, 'Forge 14.23.5.2859 · Minecraft 1.12.2')
    cb({ id: 3, kind: 'loader', target: 'forge-1.12.2-14.23.5.2859', state: 'running', phase: 'processing', doneFiles: 0, totalFiles: 0, doneBytes: 0, totalBytes: 0, error: null })
  }, 50)
  return () => { clearTimeout(t); window.removeEventListener('mock-task', fromMock) }
}

export const onUpdate = (cb: (u: UpdateView) => void) => onEvent<UpdateView>('update', cb)
