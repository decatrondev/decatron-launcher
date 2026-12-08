// Datos de muestra SOLO para ver la interfaz en el navegador (capturas). La app real nunca los usa.
// ?demo=offline muestra el aviso sin conexión; ?demo=downloads, descargas en curso.
import type { SettingsView, VersionList } from './api'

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
  tasksRunning: false,
}

const versions = (): VersionList => {
  const rows: VersionList['versions'] = [
    { id: '26.4-rc-2', kind: 'snapshot', releaseTime: '2026-12-03T10:00:00+00:00', installed: false },
    { id: '26.3', kind: 'release', releaseTime: '2026-11-18T10:00:00+00:00', installed: true },
    { id: '26.2', kind: 'release', releaseTime: '2026-09-09T10:00:00+00:00', installed: false },
    { id: '1.21.4', kind: 'release', releaseTime: '2024-12-03T10:00:00+00:00', installed: false },
    { id: '1.20.1', kind: 'release', releaseTime: '2023-06-12T10:00:00+00:00', installed: true },
    { id: '1.16.5', kind: 'release', releaseTime: '2021-01-14T10:00:00+00:00', installed: false },
    { id: '1.12.2', kind: 'release', releaseTime: '2017-09-18T10:00:00+00:00', installed: false },
    { id: '1.8.9', kind: 'release', releaseTime: '2015-12-09T10:00:00+00:00', installed: false },
    { id: 'b1.7.3', kind: 'old_beta', releaseTime: '2011-07-08T10:00:00+00:00', installed: false },
    { id: 'a1.2.6', kind: 'old_alpha', releaseTime: '2010-12-02T10:00:00+00:00', installed: false },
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
    default: return r(undefined)
  }
}
