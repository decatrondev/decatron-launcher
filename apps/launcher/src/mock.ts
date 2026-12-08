// Datos de muestra SOLO para ver la interfaz en el navegador (capturas). La app real nunca los usa.
// ?demo=offline muestra el aviso sin conexión; ?demo=downloads, descargas en curso; ?demo=empty, sin instancias.
import type { Instance, SettingsView, VersionList } from './api'

const demo = () => new URLSearchParams(location.search).get('demo')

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
  tasksRunning: false,
}

const base = '/home/jugador/.local/share/net.decatron.launcher/instances'
const make = (id: string, name: string, version: string, extra: Partial<Instance> = {}): Instance => ({
  id, name, version, versionInstalled: true, created: 0, selected: false, autoMemoryMb: 4096,
  gameDir: `${base}/${id}/minecraft`, memory: { mode: 'auto' }, javaPath: null, jvmArgs: '', resolution: null, ...extra,
})
let instances: Instance[] = demo() === 'empty' ? [] : [
  make('serie-de-invierno', 'Serie de invierno', '26.3', { selected: true }),
  make('creativo-con-amigos', 'Creativo con amigos', '1.20.1', { memory: { mode: 'fixed', mb: 6144 }, resolution: { width: 1600, height: 900 } }),
  make('nostalgia-1-8', 'Nostalgia 1.8', '1.8.9', { versionInstalled: false, autoMemoryMb: null }),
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

export async function mock<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const r = (v: unknown) => v as T
  switch (cmd) {
    case 'settings_get': return r(settings)
    case 'settings_set_discord': settings = { ...settings, discord: Boolean(args?.on), discordStatus: args?.on ? 'unconfigured' : 'off' }; return r(settings)
    case 'settings_set_java': settings = { ...settings, javaMode: args?.mode as SettingsView['javaMode'] }; return r(settings)
    case 'versions_list': return r(versions())
    case 'version_java': return r({ component: 'java-runtime-delta', major: 21, state: 'missing', offerSize: 52_400_000, offerVersion: '21.0.13.1-1', manualMajor: null })
    case 'settings_set_memory': settings = { ...settings, memory: args?.memory as SettingsView['memory'] }; return r(settings)
    case 'instances_list': return r(instances)
    case 'instance_select': instances = instances.map(i => ({ ...i, selected: i.id === args?.id })); return r(undefined)
    case 'instance_create': {
      const i = make(`nueva-${instances.length}`, String(args?.name), String(args?.version), { selected: !instances.some(x => x.selected) })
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
    case 'instance_delete': instances = instances.filter(i => i.id !== args?.id); return r(undefined)
    default: return r(undefined)
  }
}
