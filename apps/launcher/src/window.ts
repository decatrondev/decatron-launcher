// Botones de la ventana propia. Fuera de Tauri (por ejemplo, viendo la interfaz en el navegador
// para las capturas) no hacen nada.
import { getCurrentWindow } from '@tauri-apps/api/window'

export const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const win = () => (inTauri ? getCurrentWindow() : null)

export const minimize = () => win()?.minimize()
export const toggleMaximize = () => win()?.toggleMaximize()
export const close = () => win()?.close()

/** Avisa cuando la ventana se maximiza o se restaura, para cambiar el icono del botón. */
export function onMaximizedChange(cb: (max: boolean) => void): () => void {
  const w = win()
  if (!w) return () => {}
  let stop: (() => void) | undefined
  let alive = true
  w.isMaximized().then(m => alive && cb(m))
  w.onResized(() => { w.isMaximized().then(m => alive && cb(m)) }).then(u => { if (alive) stop = u; else u() })
  return () => { alive = false; stop?.() }
}
