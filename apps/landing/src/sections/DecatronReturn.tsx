import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import brand from '@brand'

/**
 * La dirección del launcher en este equipo. El launcher pone en `state` su puerto y un dato al azar
 * (`<puerto>.<azar>`); solo se va a 127.0.0.1 y solo con lo que trae el inicio de sesión.
 */
export function launcherUrl(search: string): string | null {
  const q = new URLSearchParams(search)
  const state = q.get('state') ?? ''
  const port = Number(/^(\d{4,5})\.[\w-]{43}$/.exec(state)?.[1])
  const [code, error] = [q.get('code'), q.get('error')]
  if (!(port >= 1024 && port <= 65535) || (!code && !error)) return null
  return `http://127.0.0.1:${port}/?${new URLSearchParams(code ? { code, state } : { error: error!, state })}`
}

// Página /auth/decatron: pasa al launcher lo que decatron.net devuelve al entrar. Aquí no se guarda nada, y el
// código solo sirve junto con un dato que nunca sale del launcher (PKCE).
export function DecatronReturn() {
  const { t } = useTranslation()
  const [url] = useState(() => launcherUrl(window.location.search))
  const [slow, setSlow] = useState(false)
  useEffect(() => {
    document.title = `${t('decatronReturn.title')} · ${brand.name}`
  }, [t])
  useEffect(() => {
    if (!url) return
    window.location.replace(url)
    const id = setTimeout(() => setSlow(true), 3000)
    return () => clearTimeout(id)
  }, [url])

  return (
    <article className="wrap legal">
      <h1>{t(url ? 'decatronReturn.going' : 'decatronReturn.title')}</h1>
      {!url && <p className="sub">{t('decatronReturn.direct')}</p>}
      {url && !slow && <p className="sub" role="status">{t('decatronReturn.wait')}</p>}
      {url && slow && (
        <>
          <p className="sub" role="status">{t('decatronReturn.slow')}</p>
          <p><a className="btn primary" href={url} rel="noreferrer">{t('decatronReturn.button')}</a></p>
        </>
      )}
    </article>
  )
}
