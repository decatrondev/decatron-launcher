// Abrir una serie desde otra pantalla (el panel derecho o una instancia), también si «Series» ya está a la vista.
let wanted: string | null = null
let listener: ((code: string) => void) | null = null

export function openSeries(code: string) {
  if (listener) listener(code)
  else wanted = code
}

/** La serie que se pidió abrir antes de mostrar la pantalla. */
export function takeWanted(): string | null {
  const code = wanted
  wanted = null
  return code
}

export function onOpenSeries(f: ((code: string) => void) | null) {
  listener = f
}
