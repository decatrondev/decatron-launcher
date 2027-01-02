// Datos de muestra SOLO para ver la interfaz en el navegador (capturas). La app real nunca los usa.
// ?demo=offline muestra el aviso sin conexión; ?demo=downloads, descargas en curso; ?demo=empty, sin instancias;
// ?demo=fresh, la instancia elegida con la carpeta del juego vacía; ?demo=import / ?demo=import-mmc, la vista previa
// de importar (con &blocked, un archivo de un servidor no permitido). Cuentas: ?demo=noaccount, sin cuentas;
// ?demo=playing, jugando la elegida; ?demo=play-…, jugar falla con ese código.
// ?demo=update-… (ready, forced, downloading, applying, disabled, error, paused, system, available), actualizaciones del launcher.
// ?demo=packup-… (none, gone, same, done, fail), actualizar un modpack.
// ?demo=decatron, con cuenta de Decatron (decatron-expired, sesión vencida; decatron-wait, esperando el navegador; decatron-<código>, falla);
// ?demo=series (con series), series-none (sin ninguna), series-<código> (falla la lista), series-join-<código> (falla al pedir entrar);
// ?demo=vault, almacén bloqueado; ?demo=login-…, el inicio de sesión falla con ese código.
import type { AccountsView, ContentKind, ImportPreview, Instance, InstallPlan, LoaderKind, LoaderRow, LoaderVersions, ModHit, ModRow, OwnPack, Reminder, SeriesCard, SeriesDetail, SeriesEvent, SettingsView, UpdateView, VersionList } from './api'

const demo = () => new URLSearchParams(location.search).get('demo')

let channel: UpdateView['channel'] = 'estable'
const update = (): UpdateView => {
  const d = demo()?.startsWith('update-') ? demo()!.slice(7) : ''
  const base: UpdateView = { stage: 'idle', channel, current: '0.1.0', version: null, notes: null, forced: false, percent: 0, error: null, checkedAt: 1765440000, paused: null, system: false }
  const offer = { version: '0.2.0', notes: { es: 'El launcher abre más rápido\nArreglos al importar modpacks', en: 'The launcher opens faster\nFixes when importing modpacks' } }
  switch (d) {
    case 'ready': return { ...base, ...offer, stage: 'ready' }
    case 'forced': return { ...base, ...offer, stage: 'ready', forced: true }
    case 'downloading': return { ...base, ...offer, stage: 'downloading', percent: 42 }
    case 'applying': return { ...base, ...offer, stage: 'applying' }
    case 'disabled': return { ...base, stage: 'disabled' }
    case 'error': return { ...base, error: 'network' }
    case 'paused': return { ...base, paused: '0.2.0' }
    case 'system': return { ...base, system: true }
    case 'available': return { ...base, ...offer, stage: 'available', system: true }
  }
  return base
}

let settings: SettingsView = {
  dataDir: '/home/jugador/.local/share/net.decatron.launcher',
  defaultDataDir: '/home/jugador/.local/share/net.decatron.launcher',
  customDataDir: false,
  javaMode: 'auto',
  javaPath: null,
  javaAutoAvailable: true,
  discord: true,
  discordStatus: 'unconfigured',
  memory: { mode: 'auto' },
  minimizeOnPlay: true,
  seriesNotices: !location.search.includes('notices=off'),
  mutedSeries: [],
  tasksRunning: false,
}

let accounts: AccountsView = {
  accounts: ['noaccount', 'vault'].includes(demo() ?? '') || demo()?.startsWith('login-') ? [] : [
    { id: 'a1', name: 'Jugadora_01', skin: null, active: true, problem: null },
    { id: 'a2', name: 'ElOtroJugador', skin: null, active: false, problem: 'sign_in_again' },
  ],
  decatron: ['decatron', 'decatron-expired'].includes(demo() ?? '') || (demo()?.startsWith('series') && demo() !== 'series-connect') ? { name: 'StreamerDeEjemplo', login: 'streamerdeejemplo', avatar: null, problem: demo() === 'decatron-expired' ? 'sign_in_again' : null } : null,
  storage: demo() === 'file' ? 'file' : 'vault',
  problem: demo() === 'vault' ? 'vault_locked' : null,
}

const base = '/home/jugador/.local/share/net.decatron.launcher/instances'
const make = (id: string, name: string, version: string, extra: Partial<Instance> = {}): Instance => ({
  id, name, version, versionInstalled: true, created: 0, selected: false, autoMemoryMb: 4096,
  loader: null, loaderInstalled: true, profileId: version, gameDirEmpty: false,
  gameDir: `${base}/${id}/minecraft`, memory: { mode: 'auto' }, javaPath: null, jvmArgs: '', resolution: null, pack: null, series: null, ...extra,
})
/** &home: la instancia de la serie es la elegida (Inicio con su aspecto). */
const homeOfSeries = () => new URLSearchParams(location.search).has('home')
let instances: Instance[] = demo() === 'empty' ? [] : [
  // ?demo=series-look: serie sin mods con aspecto propio; &adding deja a la vista que se está agregando Fabric.
  ...(demo() === 'series-look' ? [make('aventura-en-las-islas', 'Aventura en las islas', '26.4.1', { selected: homeOfSeries(), series: { code: 'islas00001', name: 'Aventura en las islas' } })] : []),
  ...(demo() === 'series-own-old' || demo() === 'series-draft-ready' ? [make('aventura-en-las-islas', demo() === 'series-own-old' ? 'Aventura en las islas' : 'Borrador · Aventura en las islas', '26.3', {
    ...(demo() === 'series-own-old' ? { series: { code: 'islas00001', name: 'Aventura en las islas' } } : {}),
    pack: { source: 'decatron' as const, name: 'Aventura en grupo', version: 'v1', projectId: demo() === 'series-own-old' ? 'series-islas00001' : 'draft-islas00001', versionId: demo() === 'series-own-old' ? '1' : '3' },
  })] : []),
  ...(demo() === 'series-ready' || demo() === 'series-old' ? [make('aventura-en-las-islas', 'Aventura en las islas', '26.3', {
    loader: { kind: 'fabric' as const, version: '0.20.1', name: '0.20.1' }, profileId: 'fabric-loader-0.20.1-26.3', series: { code: 'islas00001', name: 'Aventura en las islas' },
    pack: { source: 'modrinth' as const, name: 'Aventura en grupo', version: '3.4.0', projectId: 'aventura', versionId: demo() === 'series-old' ? 'p1' : 'p2' },
    selected: homeOfSeries(),
  })] : []),
  make('serie-de-invierno', 'Serie de invierno', '26.3', {
    selected: !homeOfSeries(), loader: { kind: 'fabric', version: '0.20.1', name: '0.20.1' }, profileId: 'fabric-loader-0.20.1-26.3', gameDirEmpty: demo() === 'fresh',
  }),
  make('creativo-con-amigos', 'Creativo con amigos', '1.20.1', {
    memory: { mode: 'fixed', mb: 6144 }, resolution: { width: 1600, height: 900 },
    loader: { kind: 'neoforge', version: '1.20.1-47.1.106', name: '47.1.106' }, profileId: 'neoforge-1.20.1-47.1.106',
    pack: { source: 'modrinth', name: 'Aventura en grupo', version: '3.4.0', projectId: 'aventura', versionId: 'p2' },
  }),
  make('clasico-con-mods', 'Clásico con mods', '1.12.2', {
    loader: { kind: 'forge', version: '1.12.2-14.23.5.2859', name: '14.23.5.2859' }, profileId: 'forge-1.12.2-14.23.5.2859', loaderInstalled: false, gameDirEmpty: true,
  }),
  make('nostalgia-1-8', 'Nostalgia 1.8', '1.8.9', { versionInstalled: false, autoMemoryMb: null, gameDirEmpty: true }),
]

const loaderLists: Record<LoaderKind, (mc: string) => LoaderVersions['versions']> = {
  fabric: () => [
    { id: '0.20.1', name: '0.20.1', stable: true, recommended: true },
    { id: '0.20.0', name: '0.20.0', stable: false, recommended: false },
    { id: '0.19.5', name: '0.19.5', stable: false, recommended: false },
    { id: '0.16.10', name: '0.16.10', stable: true, recommended: false },
  ],
  quilt: () => [
    { id: '0.31.0-beta.6', name: '0.31.0-beta.6', stable: false, recommended: false },
    { id: '0.30.2', name: '0.30.2', stable: true, recommended: true },
    { id: '0.29.2', name: '0.29.2', stable: true, recommended: false },
  ],
  forge: mc => mc === '26.3' ? [
    { id: '26.3-66.1.11', name: '66.1.11', stable: true, recommended: true },
    { id: '26.3-66.1.10', name: '66.1.10', stable: true, recommended: false },
    { id: '26.3-66.0.2', name: '66.0.2', stable: true, recommended: false },
  ] : [],
  neoforge: mc => mc === '26.3' ? [
    { id: '26.3.0.119', name: '26.3.0.119', stable: true, recommended: true },
    { id: '26.3.0.118', name: '26.3.0.118', stable: true, recommended: false },
    { id: '26.3.0.19-beta', name: '26.3.0.19-beta', stable: false, recommended: false },
  ] : [],
}

/** ?demo=series-ready: la serie con todo su aspecto; &accent=RRGGBB cambia su color. */
const styled = () => demo() === 'series-ready'
const host = (displayName: string, platform: 'twitch' | 'kick'): SeriesCard['host'] => ({ login: displayName.toLowerCase(), displayName, platform })
const card = (code: string, name: string, extra: Partial<SeriesCard>): SeriesCard => ({
  code, name, imageUrl: null, logoUrl: null, status: 'open', maxPlayers: 20, accepted: 6, mcVersion: '26.3', loader: 'vanilla', packTitle: null, startsAt: '2027-01-09T01:00:00Z', endsAt: null,
  host: host('Canal_de_Ana', 'twitch'), me: null, ...extra,
})
let cards: SeriesCard[] = [
  card('islas00001', 'Aventura en las islas', { me: 'accepted', ...(demo() === 'series-look' ? { mcVersion: '26.4.1' } : { loader: 'fabric', packTitle: 'Aventura en grupo' }), imageUrl: demo() === 'series' ? null : '/portada.webp', logoUrl: styled() ? '/logo.webp' : null }),
  card('invier0002', 'Una serie de invierno con un nombre bastante largo para revisar', { me: 'pending', host: host('BetoJuega', 'kick') }),
  card('viejas0003', 'Reino perdido', { me: 'accepted', status: 'ended', startsAt: null }),
  card('norol00004', 'Torre de cristal', { me: 'rejected', startsAt: null }),
  card('abiert0005', 'Construcción libre', { maxPlayers: 40, accepted: 12, host: host('CarlaCrea', 'twitch') }),
  card('llena00006', 'Carrera por el Nether', { accepted: 20, loader: 'neoforge', packTitle: 'Retos extremos', host: host('DaniStream', 'kick') }),
]
/** Con &events=now el primero está en curso; con &events=canceled, cancelado. */
const events = (): SeriesEvent[] => {
  const q = new URLSearchParams(location.search).get('events'), at = (h: number) => new Date(Date.now() + h * 3600_000).toISOString()
  const one = (i: number, hours: number, title: string, more: Partial<SeriesEvent> = {}): SeriesEvent => ({ eventId: i, date: `d${i}`, title, note: '', startsAt: at(hours), endsAt: null, weekly: false, canceled: false, moved: false, ...more })
  return [
    one(1, q === 'now' ? -0.5 : 5, 'Episodio 3: la isla nueva', { note: 'Traigan comida y una cama. Entramos todos juntos.', canceled: q === 'canceled' }),
    one(2, 53, 'Un evento con un título bastante largo para revisar cómo se acomoda en cualquier ventana', { moved: true }),
    one(3, 100, 'Construcción en grupo', { canceled: true }), one(4, 172, 'Episodio 4'), one(5, 340, 'Episodio 5'), one(6, 508, 'Episodio 6'), one(7, 676, 'Episodio 7'),
  ]
}
/** Con &reminder=1, un aviso a la vista; con &reminder=2, dos. */
export const demoReminders = (): Reminder[] => ['Episodio 3: la isla nueva', 'Un evento con un título bastante largo para revisar cómo se acomoda en cualquier ventana'].slice(0, Number(new URLSearchParams(location.search).get('reminder'))).map((title, i) => ({
  id: `${i}`, code: 'abcdefghij', series: 'Aventura en las islas', title, startsAt: new Date(Date.now() + (25 + i * 20) * 60_000).toISOString(),
  text: { es: 'Empieza en {minutes} min, a las {time}.', en: 'Starts in {minutes} min, at {time}.' },
}))
/** ?demo=series-own (trae archivos del streamer), series-own-old (cambió, con nota), series-draft (borrador del dueño), series-draft-ready (ya instalado y probado). */
const ownDemo = () => (demo()?.startsWith('series-own') || demo()?.startsWith('series-draft')) ?? false
const ownPack = (id: number, more: Partial<OwnPack> = {}): OwnPack => ({ id, number: id, name: 'Aventura en grupo', note: '', mcVersion: '1.21.1', loader: 'neoforge', size: 18_400_000, blocking: 0, testedAt: null, ...more })
const seriesDetail = ({ me, ...c }: SeriesCard): SeriesDetail => ({
  series: {
    ...c, bannerUrl: styled() ? '/banner.webp' : null, backgroundUrl: styled() ? '/fondo.webp' : null,
    accent: styled() ? `#${new URLSearchParams(location.search).get('accent') ?? '22c55e'}` : null,
    links: styled() ? (['twitch', 'kick', 'youtube', 'discord', 'tiktok', 'instagram', 'x', 'web'] as const).map(kind => ({ kind, url: `https://ejemplo.net/${kind}` })) : [],
    news: styled() ? [
      { id: 5, title: 'Nuevo evento este viernes', body: 'A las 20:00 abrimos la isla nueva. Traigan comida y una cama.\n\nLa zona vieja sigue abierta para quien quiera terminar su casa.', imageUrl: '/banner.webp', pinned: true, createdAt: '2026-12-30T20:00:00Z' },
      { id: 4, title: 'Mantenimiento', body: 'El servidor estará cerrado el martes por la mañana.', imageUrl: null, pinned: false, createdAt: '2026-12-29T20:00:00Z' },
      { id: 3, title: 'Un título bastante largo para revisar cómo se acomoda en ventanas de cualquier tamaño', body: '', imageUrl: null, pinned: false, createdAt: '2026-12-28T20:00:00Z' },
      { id: 2, title: 'Primeros días', body: 'Gracias a todos por venir.', imageUrl: null, pinned: false, createdAt: '2026-12-27T20:00:00Z' },
    ] : [],
    events: styled() ? events() : [],
    noticeMinutes: styled() ? 30 : null,
    sponsors: styled() ? [
      { name: 'Patrocinador uno', url: 'https://ejemplo.net/uno', logo: '/logo.webp' }, { name: 'Sin página', url: '', logo: '/logo.webp' },
      { name: 'Un patrocinador con un nombre bastante largo', url: 'https://ejemplo.net/tres', logo: null },
    ] : [],
    description: 'Una serie tranquila para construir y explorar juntos. Jugamos viernes y sábados.',
    ...(ownDemo() ? { packProjectId: `series-${c.code}`, packVersionId: '2', packVersionName: 'v2' }
      : { packProjectId: c.packTitle ? 'aventura' : null, packVersionId: c.packTitle ? 'p2' : null, packVersionName: c.packTitle ? '3.4.0' : null }),
    ownPack: ownDemo() ? ownPack(2, { note: 'Cambiamos el mapa por uno más liviano y quitamos dos mods que hacían lento el juego en equipos modestos.' }) : null,
    ownDraft: demo() === 'series-draft' ? ownPack(3, { blocking: 1 }) : demo() === 'series-draft-ready' ? ownPack(3, { testedAt: '2026-12-31T20:00:00Z' }) : null,
    rules: '1. No romper lo que hicieron otros.\n2. Respetar a todos en el chat.\n3. Sin trampas.', question: '¿Qué te gustaría construir?',
    requirement: { mode: c.code === 'abiert0005' ? 'followers' : 'subscribers', minSubTier: 1, minFollowDays: 30, approval: 'manual' },
  },
  me: { isOwner: demo()?.startsWith('series-draft') ?? false, blocked: false, status: me, mcName: me && 'Ana_Builds', mcUuid: me && 'a', canPlay: me === 'accepted' && c.status !== 'ended', hasAddress: true },
})

const installedLoaders: LoaderRow[] = [
  { id: 'fabric-loader-0.20.1-26.3', kind: 'fabric', version: '0.20.1', name: '0.20.1', minecraft: '26.3', usedBy: 1 },
  { id: 'neoforge-1.20.1-47.1.106', kind: 'neoforge', version: '1.20.1-47.1.106', name: '47.1.106', minecraft: '1.20.1', usedBy: 1 },
  { id: 'quilt-loader-0.30.2-26.3', kind: 'quilt', version: '0.30.2', name: '0.30.2', minecraft: '26.3', usedBy: 0 },
]

const versions = (): VersionList => {
  const rows: VersionList['versions'] = [
    { id: '26.4-rc-2', kind: 'snapshot', releaseTime: '2026-12-03T10:00:00+00:00', installed: false, usedBy: 0 },
    { id: '26.3', kind: 'release', releaseTime: '2026-11-18T10:00:00+00:00', installed: true, usedBy: 1 },
    { id: '26.2', kind: 'release', releaseTime: '2026-09-09T10:00:00+00:00', installed: false, usedBy: 0 },
    { id: '1.21.4', kind: 'release', releaseTime: '2024-12-03T10:00:00+00:00', installed: false, usedBy: 0 },
    { id: '1.20.1', kind: 'release', releaseTime: '2023-06-12T10:00:00+00:00', installed: true, usedBy: 0 },
    { id: '1.16.5', kind: 'release', releaseTime: '2021-01-14T10:00:00+00:00', installed: false, usedBy: 0 },
    { id: '1.12.2', kind: 'release', releaseTime: '2017-09-18T10:00:00+00:00', installed: false, usedBy: 0 },
    { id: '1.8.9', kind: 'release', releaseTime: '2015-12-09T10:00:00+00:00', installed: false, usedBy: 0 },
    { id: 'b1.7.3', kind: 'old_beta', releaseTime: '2011-07-08T10:00:00+00:00', installed: false, usedBy: 0 },
    { id: 'a1.2.6', kind: 'old_alpha', releaseTime: '2010-12-02T10:00:00+00:00', installed: false, usedBy: 0 },
  ]
  if (demo() === 'offline') return { source: 'offline', latestRelease: null, latestSnapshot: null, versions: rows.filter(r => r.installed) }
  return { source: 'online', latestRelease: '26.3', latestSnapshot: '26.4-rc-2', versions: rows }
}

// Mods de ejemplo (nombres inventados; sin íconos para no pedir nada a internet en las capturas).
const hit = (id: string, title: string, author: string, downloads: number, description: string, cats: string[]): ModHit => ({
  project_id: id, slug: id, title, author, downloads, description, icon_url: null, display_categories: cats, date_modified: '2026-11-20T10:00:00Z',
})
const hits: ModHit[] = [
  hit('rendimiento', 'Rendimiento Plus', 'equipo-luz', 48_200_000, 'Hace que el juego vaya más fluido en equipos modestos sin cambiar cómo se ve.', ['optimization']),
  hit('minimapa', 'Minimapa simple', 'cartografa', 9_400_000, 'Un mapa pequeño en una esquina con puntos de referencia que puedes nombrar.', ['utility', 'adventure']),
  hit('biblioteca', 'Biblioteca común', 'herramientas-mc', 61_000_000, 'Piezas compartidas que necesitan muchos otros mods. Sola no cambia nada del juego.', ['library']),
  hit('muebles', 'Muebles y decoración', 'carpinteria', 2_150_000, 'Sillas, mesas, lámparas y estantes para decorar tus casas, con recetas sencillas.', ['decoration']),
  hit('cielo', 'Cielo nítido', 'nubes-altas', 830_000, 'Nubes y estrellas más bonitas, con opciones para elegir cuánto cambian.', ['decoration']),
  hit('inventario', 'Inventario ordenado', 'orden-total', 5_600_000, 'Ordena cofres e inventario con un botón y muestra cuánto queda de cada cosa.', ['storage', 'utility']),
]
const looks: Record<Exclude<ContentKind, 'mod'>, ModHit[]> = {
  resourcepack: [
    hit('piedra-suave', 'Piedra suave 32x', 'taller-pixel', 21_300_000, 'Las texturas de siempre con el doble de detalle, sin cambiar el estilo del juego.', ['32x', 'vanilla-like']),
    hit('caras-vivas', 'Animales con más vida', 'equipo-luz', 14_900_000, 'Animaciones nuevas para animales y monstruos. Funciona mejor con un mod de modelos.', ['entities', 'models']),
    hit('hojas', 'Hojas frondosas', 'jardin-cubico', 6_700_000, 'Árboles y arbustos con hojas más redondas y tupidas.', ['blocks', 'realistic']),
  ],
  shader: [
    hit('atardecer', 'Atardecer dorado', 'luz-y-sombra', 33_800_000, 'Sombras suaves, agua con reflejos y atardeceres cálidos, con ajustes para equipos modestos.', ['fantasy', 'shadows', 'low']),
    hit('nitido', 'Nítido y ligero', 'equipo-luz', 8_200_000, 'Luces y sombras sencillas que casi no bajan los cuadros por segundo.', ['vanilla-like', 'potato']),
  ],
}
const pack = (file: string, title: string | null, version: string | null, enabled: boolean, size: number, fits: boolean | null = true): ModRow => ({
  file, enabled, size, source: title ? 'modrinth' : 'manual', projectId: title && file, slug: title && file, title, iconUrl: null, versionId: version, versionNumber: version, versionType: version && 'release', fits: title ? fits : null,
})
const instancePacks: Record<Exclude<ContentKind, 'mod'>, ModRow[]> = {
  resourcepack: [
    pack('Hojas frondosas 9.4.zip', 'Hojas frondosas', '9.4', true, 3_200_000),
    pack('Piedra suave 32x - 1.21.4.zip', 'Piedra suave 32x', '1.21.4', true, 10_400_000),
    pack('Animales con vida 1.9.zip', 'Animales con más vida', '1.9', false, 1_900_000, false),
    pack('mis-texturas', null, null, false, 0),
  ],
  shader: [pack('AtardecerDorado_r5.zip', 'Atardecer dorado', 'r5', true, 560_000), pack('Nitido-2.1.zip', 'Nítido y ligero', '2.1', false, 240_000)],
}
const shaderState = (new URLSearchParams(location.search).get('shadermod') ?? 'missing') as 'ready' | 'off' | 'missing' | 'unavailable'
const rowsOf = (args: Record<string, unknown> | undefined): ModRow[] =>
  args?.kind === 'mod' ? instanceMods[String(args.folder)] ?? [] : String(args?.folder) === 'serie-de-invierno' ? instancePacks[args?.kind as 'shader'] : []
const setRows = (args: Record<string, unknown> | undefined, rows: ModRow[]) => {
  if (args?.kind === 'mod') instanceMods[String(args.folder)] = rows
  else instancePacks[args?.kind as 'shader'] = [...rows.filter(x => x.enabled), ...rows.filter(x => !x.enabled)]
}
const instanceMods: Record<string, ModRow[]> = {
  'serie-de-invierno': [
    { file: 'biblioteca-0.112.0.jar', enabled: true, size: 2_100_000, source: 'modrinth', projectId: 'biblioteca', slug: 'biblioteca', title: 'Biblioteca común', iconUrl: null, versionId: 'b1', versionNumber: '0.112.0', versionType: 'release', fits: true },
    { file: 'mi-mod-casero.jar', enabled: true, size: 45_000, source: 'manual', projectId: null, slug: null, title: null, iconUrl: null, versionId: null, versionNumber: null, versionType: null, fits: null },
    { file: 'minimapa-3.2.jar', enabled: false, size: 820_000, source: 'modrinth', projectId: 'minimapa', slug: 'minimapa', title: 'Minimapa simple', iconUrl: null, versionId: 'm1', versionNumber: '3.2', versionType: 'release', fits: true },
    { file: 'rendimiento-0.6.13.jar', enabled: true, size: 1_200_000, source: 'modrinth', projectId: 'rendimiento', slug: 'rendimiento', title: 'Rendimiento Plus', iconUrl: null, versionId: 'r1', versionNumber: '0.6.13', versionType: 'release', fits: true },
    { file: 'viejo-forge-1.0.jar', enabled: true, size: 300_000, source: 'modrinth', projectId: 'viejo', slug: 'viejo', title: 'Herramientas antiguas', iconUrl: null, versionId: 'v1', versionNumber: '1.0', versionType: 'release', fits: false },
  ],
}

// Modpacks de ejemplo (nombres inventados).
const packHits: ModHit[] = [
  hit('aventura', 'Aventura en grupo', 'serie-norte', 3_400_000, 'Más de cien mods de exploración y jefes pensados para jugar con amigos en un servidor.', ['adventure', 'multiplayer']),
  hit('ligero', 'Ligero y fluido', 'equipo-luz', 12_800_000, 'Solo mods de rendimiento: el juego de siempre, pero más rápido en equipos modestos.', ['optimization', 'lightweight']),
  hit('tecnico', 'Fábricas y máquinas', 'ingenieria-mc', 1_900_000, 'Automatiza todo con máquinas, cables y cintas. Para partidas largas.', ['technology']),
]
const preview = (from: 'mrpack' | 'mmc'): ImportPreview => from === 'mrpack' ? {
  path: '/home/jugador/Descargas/Aventura en grupo 3.4.0.mrpack', kind: 'mrpack', name: 'Aventura en grupo', packVersion: '3.4.0',
  summary: 'Más de cien mods de exploración y jefes pensados para jugar con amigos.', minecraft: '1.20.1',
  loader: { kind: 'fabric', version: '0.16.10', name: '0.16.10' }, loaderError: null, loaderWanted: '0.16.10',
  files: 112, downloadSize: 286_000_000,
  optional: [{ path: 'mods/minimapa-3.2.jar', size: 820_000 }, { path: 'shaderpacks/sombras-suaves.zip', size: 4_100_000 }],
  blocked: new URLSearchParams(location.search).has('blocked') ? [{ path: 'mods/extra-privado.jar', reason: 'host' }] : [], unknown: [], unsupported: [], dropped: [],
  copyFiles: 214, copyBytes: 3_900_000, skipped: 0, memory: { mode: 'auto' }, jvmArgs: '', resolution: null, projectId: null, versionId: null,
} : {
  path: '/home/jugador/.local/share/PrismLauncher/instances/Serie vieja', kind: 'mmc', name: 'Serie vieja', packVersion: null, summary: null,
  minecraft: '1.12.2', loader: { kind: 'forge', version: '1.12.2-14.23.5.2859', name: '14.23.5.2859' }, loaderError: null, loaderWanted: '14.23.5.2859',
  files: 0, downloadSize: 0, optional: [], blocked: [], unknown: [], unsupported: ['custom.jarmod.6f2a'], dropped: ['java_path'],
  copyFiles: 3_812, copyBytes: 1_240_000_000, skipped: 0, memory: { mode: 'fixed', mb: 6144 }, jvmArgs: '-XX:+UseG1GC', resolution: null, projectId: null, versionId: null,
}

/** En la muestra, ?demo=import o ?demo=import-mmc abren la ventana de importar con su vista previa. */
export function demoImport(): { path: string } | null {
  if (demo() === 'import') return { path: '/home/jugador/Descargas/Aventura en grupo 3.4.0.mrpack' }
  if (demo() === 'import-mmc') return { path: '/home/jugador/.local/share/PrismLauncher/instances/Serie vieja' }
  return null
}

export async function mock<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const r = (v: unknown) => v as T
  switch (cmd) {
    case 'update_status': case 'update_check': case 'update_apply': return r(update())
    case 'update_set_channel': channel = args?.channel as UpdateView['channel']; return r(update())
    case 'app_ready': return r(undefined)
    case 'settings_get': return r(settings)
    case 'settings_set_discord': settings = { ...settings, discord: Boolean(args?.on), discordStatus: args?.on ? 'unconfigured' : 'off' }; return r(settings)
    case 'settings_set_java': settings = { ...settings, javaMode: args?.mode as SettingsView['javaMode'] }; return r(settings)
    case 'versions_list': return r(versions())
    case 'version_java': return r({ component: 'java-runtime-delta', major: 21, state: 'missing', offerSize: 52_400_000, offerVersion: '21.0.13.1-1', manualMajor: null })
    case 'settings_set_memory': settings = { ...settings, memory: args?.memory as SettingsView['memory'] }; return r(settings)
    case 'instances_list': return r(instances)
    case 'instance_select': instances = instances.map(i => ({ ...i, selected: i.id === args?.id })); return r(undefined)
    case 'loader_versions': return r({ source: 'online', versions: loaderLists[args?.kind as LoaderKind](String(args?.mc)) })
    case 'loaders_installed': return r(installedLoaders)
    case 'mods_search': {
      const q = String(args?.query ?? '').toLowerCase()
      const list = (args?.kind === 'mod' ? hits : looks[args?.kind as 'shader']).filter(h => !q || h.title.toLowerCase().includes(q))
      return r({ hits: list, total_hits: list.length, offset: 0 })
    }
    case 'mod_versions': return r([
      { id: 'v3', versionNumber: '3.3-beta.1', versionType: 'beta', date: '2026-11-28T00:00:00Z' },
      { id: 'v2', versionNumber: '3.2', versionType: 'release', date: '2026-11-02T00:00:00Z' },
      { id: 'v1', versionNumber: '3.1', versionType: 'release', date: '2026-09-15T00:00:00Z' },
    ])
    case 'mod_plan': {
      const kind = args?.kind as ContentKind
      const h = [...hits, ...looks.resourcepack, ...looks.shader].find(x => x.project_id === args?.project)!
      const iris = (id: string, title: string, size: number) => ({ kind: 'mod' as const, projectId: id, title, iconUrl: null, versionId: id, versionNumber: '1.8.8', versionType: 'release', size, dependency: true, shaderMod: true })
      const plan: InstallPlan = {
        items: [
          { kind, shaderMod: false, projectId: h.project_id, title: h.title, iconUrl: null, versionId: 'x1', versionNumber: '2.4.0', versionType: 'release', size: 1_400_000, dependency: false },
          ...(kind === 'mod' ? [{ kind, shaderMod: false, projectId: 'soporte', title: 'Soporte de configuración', iconUrl: null, versionId: 'x2', versionNumber: '15.0.1', versionType: 'release', size: 350_000, dependency: true }] : []),
          ...(kind === 'shader' && shaderState === 'missing' ? [iris('iris', 'Iris', 2_600_000), iris('sodium', 'Sodium', 1_300_000)] : []),
        ],
        shaderMod: kind === 'shader' ? { project: 'iris', name: 'Iris', state: shaderState } : null,
        missing: [],
        conflicts: h.project_id === 'cielo' ? ['Rendimiento Plus'] : [],
      }
      return r(plan)
    }
    case 'mod_install': return r(1)
    case 'modpacks_search': {
      const q = String(args?.query ?? '').toLowerCase()
      const list = packHits.filter(h => !q || h.title.toLowerCase().includes(q))
      return r({ hits: list, total_hits: list.length, offset: 0 })
    }
    case 'modpack_versions': return r([
      { id: 'p3', versionNumber: '3.5.0-beta', versionType: 'beta', date: '2026-11-30T00:00:00Z', gameVersions: ['1.21.4'], loaders: ['fabric'] },
      { id: 'p2', versionNumber: '3.4.0', versionType: 'release', date: '2026-11-10T00:00:00Z', gameVersions: ['1.20.1'], loaders: ['fabric'] },
      { id: 'p1', versionNumber: '3.3.2', versionType: 'release', date: '2026-08-21T00:00:00Z', gameVersions: ['1.20.1'], loaders: ['fabric'] },
    ])
    case 'pack_updates': return r({
      gone: demo() === 'packup-gone', suggested: ['packup-none', 'packup-gone'].includes(demo() ?? '') ? null : 'p5',
      versions: demo() === 'packup-gone' ? [] : [
        { id: 'p6', versionNumber: '4.1.0-beta', versionType: 'beta', date: '2026-12-20T00:00:00Z', gameVersions: ['26.3'], loaders: ['neoforge'] },
        ...(demo() === 'packup-none' ? [] : [
          { id: 'p5', versionNumber: '4.0.0', versionType: 'release', date: '2026-12-12T00:00:00Z', gameVersions: [demo() === 'packup-same' ? '1.20.1' : '26.3'], loaders: ['neoforge'] },
          { id: 'p4', versionNumber: '3.4.1', versionType: 'release', date: '2026-11-22T00:00:00Z', gameVersions: ['1.20.1'], loaders: ['neoforge'] },
        ]),
      ],
    })
    case 'pack_update_preview': {
      const same = demo() === 'packup-same'
      return r({
        minecraft: same ? '1.20.1' : '26.3', loader: same ? { kind: 'neoforge', version: '1.20.1-47.1.106', name: '47.1.106' } : { kind: 'neoforge', version: '26.3.0.119', name: '26.3.0.119' },
        loaderError: null, loaderWanted: '26.3.0.119',
        updated: [['Rendimiento Plus', 'rendimiento-0.6.13.jar', 'rendimiento-0.7.0.jar'], ['Biblioteca común', 'biblioteca-0.112.0.jar', 'biblioteca-0.140.1.jar'], ['Minimapa simple', 'minimapa-3.2.jar', 'minimapa-4.0.jar'], [null, 'jefes-extra-1.1.jar', 'jefes-extra-1.2.jar']].map(([title, from, to]) => ({ title, from, to })),
        added: [{ title: 'Muebles y decoración', from: null, to: 'muebles-2.0.jar' }], removed: [{ title: 'Herramientas antiguas', from: 'viejo-1.0.jar', to: null }],
        leftOut: [{ title: 'Cielo nítido', from: null, to: 'cielo-1.4.jar' }], optional: same ? [] : [{ path: 'shaderpacks/sombras-suaves.zip', size: 4_100_000 }], blocked: [],
        settings: 23, saved: ['config/minimapa.json', 'config/jefes-extra.toml'], own: 3, unfit: same ? [] : ['Inventario ordenado', 'mi-mod-casero.jar'], downloadSize: 164_000_000, instanceSize: 1_340_000_000,
      })
    }
    case 'pack_update_start': {
      if (demo() === 'packup-fail') throw { code: 'no_space' }
      const done = demo() === 'packup-done'
      window.dispatchEvent(new CustomEvent('mock-task', { detail: { id: 8, kind: 'import', target: args?.id, state: done ? 'done' : 'running', phase: 'files', doneFiles: 31, totalFiles: 84, doneBytes: 71_000_000, totalBytes: 164_000_000, error: null } }))
      return r(8)
    }
    case 'modpack_fetch': return r({ ...preview('mrpack'), projectId: String(args?.project), versionId: 'p2' })
    case 'import_inspect': return r(preview(String(args?.path).endsWith('.mrpack') ? 'mrpack' : 'mmc'))
    case 'import_start':
      // La muestra deja la importación en curso para ver el avance.
      window.dispatchEvent(new CustomEvent('mock-task', { detail: { id: 7, kind: 'import', target: 'importada', state: 'running', phase: 'files', doneFiles: 41, totalFiles: 112, doneBytes: 98_000_000, totalBytes: 286_000_000, error: null } }))
      return r({ task: 7, folder: 'importada' })
    case 'mods_list': return r(rowsOf(args))
    case 'packs_info': return r({ canEnable: true, shaderMod: args?.kind === 'shader' ? { project: 'iris', name: 'Iris', state: shaderState } : null })
    case 'pack_move': {
      const rows = [...instancePacks.resourcepack]
      const at = rows.findIndex(x => x.file === args?.file)
      const to = at + (args?.up ? -1 : 1)
      ;[rows[at], rows[to]] = [rows[to], rows[at]]
      instancePacks.resourcepack = rows
      return r(undefined)
    }
    case 'mods_updates': return r(args?.kind === 'mod' ? [{ file: 'rendimiento-0.6.13.jar', versionId: 'r2', versionNumber: '0.6.14' }] : args?.kind === 'shader' ? [] : [{ file: 'Hojas frondosas 9.4.zip', versionId: 'h2', versionNumber: '9.5' }])
    case 'mod_set_enabled': {
      setRows(args, rowsOf(args).map(m => m.file === args?.file ? { ...m, enabled: Boolean(args?.enabled) } : args?.kind === 'shader' && args?.enabled ? { ...m, enabled: false } : m))
      return r(undefined)
    }
    case 'mod_remove': {
      setRows(args, rowsOf(args).filter(m => m.file !== args?.file))
      return r(undefined)
    }
    case 'mods_open_dir': return r(undefined)
    case 'instance_set_loader': {
      const l = args?.loader as { kind: LoaderKind; version: string } | null
      instances = instances.map(i => i.id === args?.id ? { ...i, loader: l && { ...l, name: l.version }, loaderInstalled: !l } : i)
      return r(instances.find(i => i.id === args?.id))
    }
    case 'instance_create': {
      const l = args?.loader as { kind: LoaderKind; version: string } | null
      const i = make(`nueva-${instances.length}`, String(args?.name), String(args?.version), {
        selected: !instances.some(x => x.selected), loader: l && { ...l, name: l.version }, loaderInstalled: !l, gameDirEmpty: true,
      })
      instances = [...instances, i]
      return r(i)
    }
    case 'instance_set_options': {
      instances = instances.map(i => i.id === args?.id ? { ...i, ...(args?.options as object) } : i)
      return r(instances.find(i => i.id === args?.id))
    }
    case 'instance_rename': {
      instances = instances.map(i => i.id === args?.id ? { ...i, name: String(args?.name) } : i)
      return r(instances.find(i => i.id === args?.id))
    }
    case 'settings_set_series_notices': settings = { ...settings, seriesNotices: Boolean(args?.on) }; return r(settings)
    case 'series_mute': settings = { ...settings, mutedSeries: args?.muted ? [String(args.code)] : [] }; return r(settings)
    case 'reminders_watch': case 'reminder_show': return r(null)
    case 'settings_set_minimize': settings = { ...settings, minimizeOnPlay: Boolean(args?.on) }; return r(settings)
    case 'games_list': if (demo() === 'series-look' && new URLSearchParams(location.search).has('adding')) return r([{ id: 'aventura-en-las-islas', state: 'look', startedAt: 0 }])
      return r(demo() === 'playing' ? [{ id: 'serie-de-invierno', state: 'running', startedAt: 0 }] : [])
    case 'play': if (demo() === 'crash') { window.dispatchEvent(new CustomEvent('mock-ended', { detail: { id: args?.id, how: 'crashed', code: 1 } })); return r({ withoutServer: null, withoutLook: false }) }
      if (demo() === 'series-ready' && args?.id === 'aventura-en-las-islas') return r({ withoutServer: 'series_unreachable', withoutLook: false })
      if (demo() === 'series-look' && args?.id === 'aventura-en-las-islas') return r({ withoutServer: null, withoutLook: true })
      if (demo() === 'series-old' && args?.id === 'aventura-en-las-islas') throw { code: 'series_outdated' }
      throw { code: demo()?.startsWith('play-') ? demo()!.slice(5) : 'network' }
    case 'game_log': return r(args?.id === 'serie-de-invierno' ? Array.from({ length: 40 }, (_, n) => `[18:0${n % 10}:12] [${n % 9 === 4 ? 'WARN' : 'INFO'}] Mensaje de ejemplo número ${n + 1} del juego`).join('\n') : '')
    case 'accounts_list': case 'accounts_check': case 'account_renew': return r(accounts)
    case 'account_select': accounts = { ...accounts, accounts: accounts.accounts.map(a => ({ ...a, active: a.id === args?.id })) }; return r(accounts)
    case 'account_remove': {
      const list = accounts.accounts.filter(a => a.id !== args?.id)
      accounts = { ...accounts, accounts: list.map((a, i) => ({ ...a, active: list.some(x => x.active) ? a.active : i === 0 })) }
      return r(accounts)
    }
    case 'series_list': {
      const d = demo()
      if (d?.startsWith('series-') && !['series-none', 'series-ready', 'series-old', 'series-look', 'series-prepare', 'series-other'].includes(d) && !ownDemo() && !d.startsWith('series-join-')) throw { code: d.slice(7) }
      return r(d === 'series-none' ? { mine: [], open: [] } : { mine: cards.filter(c => c.me), open: cards.filter(c => !c.me) })
    }
    case 'series_get': {
      const c = cards.find(x => x.code === String(args?.code).trim().toLowerCase())
      if (!c) throw { code: 'not_found' }
      return r(seriesDetail(c))
    }
    case 'series_join': {
      if (demo()?.startsWith('series-join-')) throw { code: demo()!.slice(12) }
      cards = cards.map(c => c.code === args?.code ? { ...c, me: 'pending' } : c)
      return r(seriesDetail(cards.find(c => c.code === args?.code)!))
    }
    case 'series_prepare':
      if (ownDemo() && !args?.accept) return r({ folder: '', task: null, blocked: [], ask: { sha1: 'ab', files: ['mod-del-streamer-1.4.0.jar', 'otro-mod-con-un-nombre-bastante-largo-para-revisar-neoforge-1.21.1-2.0.3.jar', 'shader-propio.zip'] } })
      // La muestra la deja a medias para ver el avance.
      window.dispatchEvent(new CustomEvent('mock-task', { detail: { id: 9, kind: 'import', target: 'aventura-en-las-islas', state: 'running', phase: 'files', doneFiles: 41, totalFiles: 112, doneBytes: 98_000_000, totalBytes: 286_000_000, error: null } }))
      return r({ folder: 'aventura-en-las-islas', task: 9, blocked: [], ask: null })
    case 'series_leave': cards = cards.map(c => c.code === args?.code ? { ...c, me: null } : c); return r(undefined)
    case 'decatron_renew': return r(accounts)
    case 'decatron_logout': accounts = { ...accounts, decatron: null }; return r(accounts)
    case 'decatron_login': {
      if (demo()?.startsWith('decatron-') && !['decatron-wait', 'decatron-expired'].includes(demo()!)) throw { code: demo()!.slice(9) }
      window.dispatchEvent(new CustomEvent('mock-login', { detail: { step: 'browser', url: 'https://decatron.net/oauth/authorize' } }))
      return new Promise<T>(() => {})
    }
    case 'account_login': {
      if (demo()?.startsWith('login-')) throw { code: demo()!.slice(6) }
      window.dispatchEvent(new CustomEvent('mock-login', { detail: args?.method === 'code'
        ? { step: 'code', userCode: 'ABCD1234', url: 'https://www.microsoft.com/link', minutes: 15 }
        : { step: 'browser', url: 'https://login.microsoftonline.com/' } }))
      return new Promise<T>(() => {})
    }
    case 'instance_delete': instances = instances.filter(i => i.id !== args?.id); return r(undefined)
    default: return r(undefined)
  }
}
