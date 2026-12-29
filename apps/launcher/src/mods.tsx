// Mods, paquetes de recursos y shaders de Modrinth: piezas que usan «Explorar» y el detalle de la instancia.
// La ventana del plan muestra qué se va a instalar (con sus dependencias obligatorias) antes de empezar.
import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import type { TOptions } from 'i18next'
import { Badge, Button, Checkbox, Modal, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type ContentKind, type InstallPlan, type ShaderNeed } from './api'
import { formatBytes } from './tasks'
import { CubeIcon } from './shell/icons'

/** Textos por tipo: el propio de ese tipo (`content.<tipo>.<clave>`) o, si no tiene, el común. */
export function useKindText(kind: ContentKind) {
  const { t } = useTranslation()
  return (key: string, opts?: TOptions): string => String(t([`content.${kind}.${key}`, key], opts))
}

export const modrinthPage = (kind: ContentKind, slug: string) => `https://modrinth.com/${kind}/${encodeURIComponent(slug)}`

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

/** Por qué no se verían los shaders en esta instancia (nada si está todo bien). */
export function ShaderModNotice({ need, onInstall }: { need: ShaderNeed; onInstall?: () => void }) {
  const { t } = useTranslation()
  if (need.state === 'ready') return null
  return (
    <Notice tone="warn" title={t(`content.shaderMod.${need.state}Title`, { name: need.name })}>
      {t(`content.shaderMod.${need.state}Body`, { name: need.name })}{' '}
      {need.state === 'missing' && onInstall && <Button size="sm" variant="soft" onClick={onInstall}>{t('content.shaderMod.install', { name: need.name })}</Button>}
    </Notice>
  )
}

type Ask = { folder: string; kind: ContentKind; withShaderMod: boolean; title: string; plan: InstallPlan | null; error: string | null }

/** Instalar algo en una instancia: pide el plan, lo muestra y, si se acepta, empieza la descarga. */
export function useModInstall() {
  const { t, i18n } = useTranslation()
  const [ask, setAsk] = useState<Ask | null>(null)
  const [starting, setStarting] = useState(false)

  const k = useKindText(ask?.kind ?? 'mod')

  const open = (folder: string, kind: ContentKind, project: string, title: string) => {
    setAsk({ folder, kind, title, withShaderMod: true, plan: null, error: null })
    api.planMod(folder, kind, project)
      .then(plan => setAsk(a => a && { ...a, plan }))
      .catch(e => setAsk(a => a && { ...a, error: errorCode(e) }))
  }

  const items = ask?.plan?.items.filter(i => ask.withShaderMod || !i.shaderMod) ?? []
  const needs = items.filter(i => i.dependency && !i.shaderMod).length

  const confirm = async () => {
    if (!ask?.plan) return
    setStarting(true)
    try {
      await api.installMods(ask.folder, items.map(i => ({ versionId: i.versionId, kind: i.kind })))
      setAsk(null)
    } catch (e) {
      setAsk(a => a && { ...a, error: errorCode(e) })
    } finally {
      setStarting(false)
    }
  }

  const p = ask?.plan
  const total = items.reduce((n, i) => n + i.size, 0)
  const extra = p?.items.filter(i => i.shaderMod) ?? []
  const shader = p?.shaderMod
  const modal: ReactNode = ask && (
    <Modal size="wide" title={t('mods.planTitle', { name: ask.title })} onClose={() => !starting && setAsk(null)}
      actions={<>
        <Button variant="ghost" onClick={() => setAsk(null)} disabled={starting}>{t('versions.cancel')}</Button>
        <Button variant="primary" onClick={confirm} disabled={!p || starting || !!ask.error}>
          {starting ? t('detail.working') : t('mods.installCount', { count: items.length || 1 })}
        </Button>
      </>}>
      {!p && !ask.error && <Progress label={t('mods.planning')} />}
      {ask.error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${ask.error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {p && (
        <>
          <p className="small">{needs > 0 ? k('mods.planWithDeps', { count: needs }) : k('mods.planSingle')}</p>
          <ul className="plan-list">
            {items.map(i => (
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
          {shader && extra.length > 0 && (
            <div className="shader-mod-ask">
              <Checkbox label={t('content.shaderMod.add', { list: extra.map(i => i.title).join(', ') })} checked={ask.withShaderMod}
                onChange={on => setAsk(a => a && { ...a, withShaderMod: on })} />
              <small className="muted">{t('content.shaderMod.addHint', { name: shader.name })}</small>
            </div>
          )}
          {shader && extra.length === 0 && shader.state !== 'ready' && <ShaderModNotice need={shader} />}
          <p className="muted small">{t('mods.planSize', { size: formatBytes(total, i18n.language) })}</p>
          {p.missing.length > 0 && (
            <Notice tone="warn" title={t('mods.missingTitle')}>{k('mods.missingBody', { list: p.missing.join(', ') })}</Notice>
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
