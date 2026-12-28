import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import brand from '@brand'

type Manifest = {
  channel: 'estable' | 'pruebas'
  version: string
  publishedAt: string
  notes: { es: string; en: string }
  platforms: Record<string, { installer: { url: string; size: number } }>
}

const APP_ID = 'net.decatron.launcher'
const flatpakRef = (channel: Manifest['channel']) =>
  `https://${brand.domain}/flatpak/${APP_ID}${channel === 'pruebas' ? '-beta' : ''}.flatpakref`

/** La versión más nueva publicada: la estable si hay, si no la de pruebas. Sin firma: solo se muestra. */
async function latest(): Promise<Manifest | null> {
  for (const c of ['estable', 'pruebas']) {
    try {
      const r = await fetch(`${brand.downloads}/${c}/manifest.json`, { cache: 'no-cache' })
      if (r.ok && r.headers.get('content-type')?.includes('json')) return await r.json()
    } catch { /* sin red: se muestra «todavía no hay» */ }
  }
  return null
}

async function exists(url: string) {
  try { return (await fetch(url, { method: 'HEAD', cache: 'no-cache' })).ok } catch { return false }
}

// Página /descargar: el instalador de Windows y el comando del Flatpak. Mientras solo haya versiones de
// prueba no se enlaza desde la web.
export function Download() {
  const { t, i18n } = useTranslation()
  const [m, setM] = useState<Manifest | null | undefined>(undefined)
  const [linux, setLinux] = useState(false)
  useEffect(() => {
    document.title = `${t('download.title')} · ${brand.name}`
    latest().then(async x => { setM(x); if (x) setLinux(await exists(flatpakRef(x.channel))) })
  }, [t])

  const win = m?.platforms['windows-x64']?.installer
  const mb = (n: number) => (n / 1048576).toLocaleString(i18n.language, { maximumFractionDigits: 1 })
  const date = m && new Date(m.publishedAt).toLocaleDateString(i18n.language, { dateStyle: 'long' })
  const command = m && `flatpak install --user ${flatpakRef(m.channel)}`
  const notes = m && (i18n.language === 'en' ? m.notes.en : m.notes.es).split('\n').map(l => l.trim()).filter(Boolean)
  const guide = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/installing.md' : 'es/app/instalar.md'}`

  return (
    <article className="wrap legal download">
      <a className="more" href="/">← {t('download.back')}</a>
      <h1>{t('download.title')}</h1>
      {m === undefined ? <p className="sub">{t('download.loading')}</p> : !m ? <p className="callout">{t('download.none')}</p> : (
        <>
          <p className="sub">{t('download.version', { version: m.version, date })}</p>
          {m.channel === 'pruebas' && <p className="callout">{t('download.testing')}</p>}
          <div className="cards">
            <section className="card">
              <h2>Windows</h2>
              {win ? (
                <>
                  <p>{t('download.windowsText')}</p>
                  <a className="btn primary" href={win.url}>{t('download.windowsButton', { size: mb(win.size) })}</a>
                  <p className="note">{t('download.smartscreen')}</p>
                </>
              ) : <p>{t('download.notYet')}</p>}
            </section>
            <section className="card">
              <h2>Linux</h2>
              {linux ? (
                <>
                  <p>{t('download.linuxText')}</p>
                  <code className="command">{command}</code>
                  <p className="note">{t('download.linuxNote')}</p>
                </>
              ) : <p>{t('download.notYet')}</p>}
            </section>
          </div>
          {notes && notes.length > 0 && (
            <section>
              <h2>{t('download.whatsNew')}</h2>
              <ul>{notes.map((n, i) => <li key={i}>{n}</li>)}</ul>
            </section>
          )}
        </>
      )}
      <p><a className="more" href={guide}>{t('download.guide')}</a></p>
    </article>
  )
}
