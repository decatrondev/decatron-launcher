// Cuentas de Microsoft compartidas por la pantalla «Cuentas» y el panel derecho.
import { createContext, useContext, useEffect, useState, type ReactNode } from 'react'
import { api, type Account, type AccountsView } from './api'

type State = {
  /** `null` mientras se abren. */
  view: AccountsView | null
  active: Account | undefined
  setView: (v: AccountsView) => void
}

const Ctx = createContext<State>({ view: null, active: undefined, setView: () => {} })

export function AccountsProvider({ children }: { children: ReactNode }) {
  const [view, setView] = useState<AccountsView | null>(null)
  useEffect(() => {
    // Primero se muestran las guardadas; después se renuevan las que llevan un día sin comprobarse.
    api.accounts()
      .then(v => { setView(v); return api.checkAccounts() })
      .then(setView)
      .catch(() => { setView(v => v ?? { accounts: [], decatron: null, storage: null, problem: 'disk' }) })
  }, [])
  return <Ctx.Provider value={{ view, active: view?.accounts.find(a => a.active), setView }}>{children}</Ctx.Provider>
}

export const useAccounts = () => useContext(Ctx)

/** Cara de la skin (o la inicial si no hay). Es un recorte de la imagen: cara y, encima, el gorro. */
export function Face({ account, large }: { account: Account; large?: boolean }) {
  const img = account.skin && `url("${account.skin}")`
  return (
    <span className={large ? 'face face--lg' : 'face'} aria-hidden="true"
      style={img ? { backgroundImage: `${img}, ${img}` } : undefined} data-empty={img ? undefined : ''}>
      {!img && account.name.slice(0, 1).toUpperCase()}
    </span>
  )
}
