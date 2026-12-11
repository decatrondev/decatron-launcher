// Lo que el instalador le pide al programa. Fuera de Tauri (en el navegador, para capturas) responde una
// demostración: ?demo=welcome|working|done|error|plan|plan-empty|running|removing|removed (y &lang=en).
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Phase = 'copy' | 'shortcuts' | 'prepare' | 'data' | 'sessions' | 'app'
export type Progress = { percent: number; phase: Phase }
export type Info = { version: string; uninstall: boolean; lang: string | null }
export type Plan = { version: string; dataDir: string | null; running: boolean }

const inTauri = '__TAURI_INTERNALS__' in window
const query = new URLSearchParams(location.search)
export const demo = inTauri ? null : (query.get('demo') ?? 'welcome')

const uninstalling = ['plan', 'plan-empty', 'running', 'removing', 'removed'].includes(demo ?? '')
let notify: (p: Progress) => void = () => {}

async function fake(cmd: string): Promise<unknown> {
  if (cmd === 'setup_info') return { version: '0.1.0', uninstall: uninstalling, lang: query.get('lang') } satisfies Info
  if (cmd === 'uninstall_plan') {
    return { version: '0.1.0', dataDir: demo === 'plan-empty' ? null : 'C:\\Users\\Jugadora\\AppData\\Roaming\\launcher', running: demo === 'running' } satisfies Plan
  }
  if (cmd === 'setup_install' && demo === 'error') throw { code: 'APP_RUNNING' }
  if (cmd === 'setup_install' && demo === 'working') { notify({ percent: 64, phase: 'copy' }); return new Promise(() => {}) }
  if (cmd === 'uninstall_run' && demo === 'removing') { notify({ percent: 61, phase: 'sessions' }); return new Promise(() => {}) }
}

const call = <T,>(cmd: string, args?: Record<string, unknown>) => (inTauri ? invoke<T>(cmd, args) : (fake(cmd) as Promise<T>))

export const api = {
  info: () => call<Info>('setup_info'),
  install: (desktopShortcut: boolean) => call<void>('setup_install', { options: { desktopShortcut } }),
  launch: () => call<void>('setup_launch'),
  plan: () => call<Plan>('uninstall_plan'),
  uninstall: (removeData: boolean) => call<void>('uninstall_run', { options: { removeData } }),
  minimize: () => call<void>('window_minimize'),
  close: () => call<void>('window_close'),
  ready: () => call<void>('window_ready'),
}

export const errorCode = (e: unknown) => (e as { code?: string } | null)?.code ?? 'OTHER'

/** Llama antes de empezar un trabajo: los avances llegan ahí. */
export async function onProgress(cb: (p: Progress) => void) {
  notify = cb
  if (inTauri) await listen<Progress>('progress', e => cb(e.payload))
}
