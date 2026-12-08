// Mods de Modrinth (L4): piezas que usan «Explorar» y los mods de la instancia. La ventana del plan muestra
// qué se va a instalar (el mod y sus dependencias obligatorias) antes de empezar.
import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Modal, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type InstallPlan } from './api'
import { formatBytes } from './tasks'
import { CubeIcon } from './shell/icons'

export const modrinthPage = (slug: string) => `https://modrinth.com/mod/${encodeURIComponent(slug)}`

/** Ícono del mod (de los servidores de Modrinth); si no tiene o no carga, un cubo. */
export function ModIcon({ url, size = 40 }: { url: string | null | undefined; size?: number }) {
  const [broken, setBroken] = useState(false)
  const ok = url && !broken && url.startsWith('https://cdn.modrinth.com/')
  return (
    <span className="mod-icon" style={{ width: size, height: size }} aria-hidden="true">
      {ok ? <img src={url} alt="" loading="lazy" onError={() => setBroken(true)} /> : <CubeIcon size={Math.round(size * 0.55)} />}
    </span>
  )
}

/** «12,3 M», «45 k»: descargas en corto, en el idioma elegido. */
export function shortCount(n: number, lang: string): string {
  return new Intl.NumberFormat(lang, { notation: 'compact', maximumFractionDigits: 1 }).format(n)
}

type Ask = { folder: string; title: string; plan: InstallPlan | null; error: string | null }

/** Instalar un mod en una instancia: pide el plan, lo muestra y, si se acepta, empieza la descarga. */
export function useModInstall() {
  const { t, i18n } = useTranslation()
  const [ask, setAsk] = useState<Ask | null>(null)
  const [starting, setStarting] = useState(false)

  const open = (folder: string, project: string, title: string) => {
    setAsk({ folder, title, plan: null, error: null })
    api.planMod(folder, project)
      .then(plan => setAsk(a => a && { ...a, plan }))
      .catch(e => setAsk(a => a && { ...a, error: errorCode(e) }))
  }

  const confirm = async () => {
    if (!ask?.plan) return
    setStarting(true)
    try {
      await api.installMods(ask.folder, ask.plan.items.map(i => i.versionId))
      setAsk(null)
    } catch (e) {
      setAsk(a => a && { ...a, error: errorCode(e) })
    } finally {
      setStarting(false)
    }
  }

  const p = ask?.plan
  const total = p?.items.reduce((n, i) => n + i.size, 0) ?? 0
  const modal: ReactNode = ask && (
    <Modal size="wide" title={t('mods.planTitle', { name: ask.title })} onClose={() => !starting && setAsk(null)}
      actions={<>
        <Button variant="ghost" onClick={() => setAsk(null)} disabled={starting}>{t('versions.cancel')}</Button>
        <Button variant="primary" onClick={confirm} disabled={!p || starting || !!ask.error}>
          {starting ? t('detail.working') : t('mods.installCount', { count: p?.items.length ?? 1 })}
        </Button>
      </>}>
      {!p && !ask.error && <Progress label={t('mods.planning')} />}
      {ask.error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${ask.error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {p && (
        <>
          <p className="small">{p.items.length > 1 ? t('mods.planWithDeps', { count: p.items.length - 1 }) : t('mods.planSingle')}</p>
          <ul className="plan-list">
            {p.items.map(i => (
              <li key={i.versionId}>
                <ModIcon url={i.iconUrl} size={32} />
                <span className="plan-main">
                  <b>{i.title}</b>
                  <small className="muted">{i.versionNumber}</small>
                </span>
                {i.dependency && <Badge>{t('mods.dependency')}</Badge>}
                {i.versionType !== 'release' && <Badge tone="warn">{t('loaders.test')}</Badge>}
              </li>
            ))}
          </ul>
          <p className="muted small">{t('mods.planSize', { size: formatBytes(total, i18n.language) })}</p>
          {p.missing.length > 0 && (
            <Notice tone="warn" title={t('mods.missingTitle')}>{t('mods.missingBody', { list: p.missing.join(', ') })}</Notice>
          )}
          {p.conflicts.length > 0 && (
            <Notice tone="warn" title={t('mods.conflictTitle')}>{t('mods.conflictBody', { list: p.conflicts.join(', ') })}</Notice>
          )}
        </>
      )}
    </Modal>
  )

  return { open, modal }
}
