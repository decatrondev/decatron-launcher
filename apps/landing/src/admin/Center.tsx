import type { ReactNode } from 'react'
import brand from '@brand'
import { Prefs } from './Prefs'
import type { Theme } from '../theme'

/** Pantalla con una sola tarjeta centrada (login y cambio de clave obligatorio). */
export function Center({ title, children, theme, onToggleTheme }: {
  title: string; children: ReactNode; theme: Theme; onToggleTheme: () => void
}) {
  return (
    <div className="adm-center">
      <section className="adm-card adm-dialog" aria-labelledby="adm-dialog-h">
        <p className="adm-brand"><span className="adm-mark" aria-hidden="true" />{brand.name}</p>
        <h1 id="adm-dialog-h" className="adm-dialog-h">{title}</h1>
        {children}
      </section>
      <div className="adm-prefs"><Prefs theme={theme} onToggleTheme={onToggleTheme} /></div>
    </div>
  )
}
