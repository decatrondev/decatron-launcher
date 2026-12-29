// Loaders (Fabric, Quilt, Forge y NeoForge): nombre en pantalla, insignia y el selector que usan
// «Nueva instancia» y «Cambiar loader».
import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import type { TFunction } from 'i18next'
import { Badge, Button, Notice, Progress, Segmented } from '@launcher/ui/react'
import { api, errorCode, openUrl, type LoaderKind, type LoaderRef, type LoaderVersions, type LoaderView } from './api'

export type LoaderChoice = 'vanilla' | LoaderKind
export const LOADER_KINDS: LoaderKind[] = ['fabric', 'quilt', 'forge', 'neoforge']

/** Como los escribe Modrinth. */
export const LOADER_NAMES: Record<string, string> = { fabric: 'Fabric', quilt: 'Quilt', forge: 'Forge', neoforge: 'NeoForge' }

/** Lo elegido en el selector. `version` es `null` mientras carga la lista o si el loader no tiene versiones. */
export type LoaderSelection = { choice: LoaderChoice; version: string | null }

export const selectionOf = (l: LoaderRef | null): LoaderSelection => (l ? { choice: l.kind, version: l.version } : { choice: 'vanilla', version: null })

/** Lo que se guarda: `null` es Vanilla; `undefined`, que todavía falta elegir la versión del loader. */
export function refOf(s: LoaderSelection): LoaderRef | null | undefined {
  if (s.choice === 'vanilla') return null
  return s.version ? { kind: s.choice, version: s.version } : undefined
}

/** Versión que se muestra: en Forge sin la de Minecraft («1.21.4-54.1.22» → «54.1.22»), igual que el programa. */
export function displayVersion(l: LoaderRef, mc: string): string {
  let v = l.version
  if (l.kind === 'forge' || l.kind === 'neoforge') v = v.startsWith(`${mc}-`) ? v.slice(mc.length + 1) : v
  if (l.kind === 'forge' && v.endsWith(`-${mc}`)) v = v.slice(0, -(mc.length + 1))
  return v
}

export const refFromView = (l: LoaderView | null): LoaderRef | null => (l ? { kind: l.kind, version: l.version } : null)

/** Forge y NeoForge necesitan Java para terminar de instalarse (ejecutan pasos de su instalador). */
export const needsJava = (l: LoaderRef | LoaderView | null | undefined) => l?.kind === 'forge' || l?.kind === 'neoforge'

/** «Fabric 0.16.10», «Forge 54.1.22» o «Vanilla». */
export function loaderText(t: TFunction, l: LoaderView | null): string {
  return l ? `${t(`loaders.${l.kind}`)} ${l.name}` : t('loaders.vanilla')
}

export function LoaderBadge({ loader }: { loader: LoaderView | null }) {
  const { t } = useTranslation()
  return <Badge>{loaderText(t, loader)}</Badge>
}

// Las listas se piden una vez por loader y versión mientras la app está abierta.
const lists = new Map<string, Promise<LoaderVersions>>()
function versionsOf(kind: LoaderKind, mc: string): Promise<LoaderVersions> {
  const key = `${kind}:${mc}`
  let p = lists.get(key)
  if (!p) {
    p = api.loaderVersions(kind, mc)
    p.catch(() => lists.delete(key))
    lists.set(key, p)
  }
  return p
}

const SHOWN = 30

/** Forge pide en su instalador apoyar el proyecto si se automatiza su descarga (lo leímos el 2026-12-08). */
export const FORGE_SUPPORT_URL = 'https://www.patreon.com/LexManos/'

/** Selector de loader y de su versión (la recomendada viene marcada). */
export function LoaderPicker({ mc, value, onChange }: { mc: string | null; value: LoaderSelection; onChange: (s: LoaderSelection) => void }) {
  const { t } = useTranslation()
  const [list, setList] = useState<LoaderVersions | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [retry, setRetry] = useState(0)
  const [showAll, setShowAll] = useState(false)
  const latest = useRef(value)
  latest.current = value
  const { choice } = value

  useEffect(() => {
    setList(null)
    setError(null)
    setShowAll(false)
    if (choice === 'vanilla' || !mc) return
    let alive = true
    versionsOf(choice, mc).then(l => {
      if (!alive) return
      setList(l)
      // Se mantiene la versión elegida si está en la lista; si no, la recomendada.
      const keep = l.versions.some(v => v.id === latest.current.version)
      const version = keep ? latest.current.version : (l.versions.find(v => v.recommended) ?? l.versions[0])?.id ?? null
      if (version !== latest.current.version) onChange({ choice, version })
    }).catch(e => { if (alive) setError(errorCode(e)) })
    return () => { alive = false }
  }, [choice, mc, retry, onChange])

  const name = choice === 'vanilla' ? '' : t(`loaders.${choice}`)
  const rows = list?.versions ?? []
  return (
    <div className="loader-picker">
      <span className="ui-field-label">{t('loaders.label')}</span>
      <Segmented<LoaderChoice> label={t('loaders.label')} value={choice}
        onChange={c => onChange({ choice: c, version: null })}
        options={[{ value: 'vanilla', label: t('loaders.vanilla') }, ...LOADER_KINDS.map(k => ({ value: k, label: t(`loaders.${k}`) }))]} />
      <p className="muted small">{t(`loaders.about.${choice}`)}</p>
      {choice === 'forge' && (
        <p className="muted small">
          {t('loaders.forgeSupport')}{' '}
          <Button size="sm" variant="ghost" onClick={() => openUrl(FORGE_SUPPORT_URL)}>{t('loaders.forgeSupportButton')}</Button>
        </p>
      )}

      {choice !== 'vanilla' && !mc && <p className="muted small">{t('loaders.pickMinecraft')}</p>}
      {choice !== 'vanilla' && mc && !list && !error && <Progress label={t('loaders.loading', { loader: name })} />}
      {error && (
        <Notice tone="warn" title={t('loaders.loadFailed', { loader: name })}>
          {t(`errors.${error}`, { defaultValue: t('errors.internal') })}{' '}
          <Button size="sm" variant="ghost" onClick={() => setRetry(n => n + 1)}>{t('versions.retry')}</Button>
        </Notice>
      )}
      {list && rows.length === 0 && (
        <Notice title={t('loaders.noneTitle', { loader: name, mc })}>{t(`loaders.none.${choice}`, { mc })}</Notice>
      )}
      {list && rows.length > 0 && (
        <>
          {list.source === 'cached' && <Notice title={t('loaders.cachedTitle')}>{t('loaders.cachedBody')}</Notice>}
          <span className="ui-field-label">{value.version
            ? t('loaders.versionChosen', { loader: name, version: rows.find(r => r.id === value.version)?.name ?? value.version })
            : t('loaders.version', { loader: name })}</span>
          <div className="pick-list pick-list--short" role="radiogroup" aria-label={t('loaders.version', { loader: name })}>
            {(showAll ? rows : rows.slice(0, SHOWN)).map(v => (
              <button key={v.id} type="button" role="radio" aria-checked={v.id === value.version} className="pick-item"
                onClick={() => onChange({ choice, version: v.id })}>
                <b>{v.name}</b>
                {v.recommended && <Badge tone="accent">{t('loaders.recommended')}</Badge>}
                {!v.stable && <Badge tone="warn">{t('loaders.test')}</Badge>}
              </button>
            ))}
          </div>
          {!showAll && rows.length > SHOWN && (
            <div><Button size="sm" variant="ghost" onClick={() => setShowAll(true)}>{t('loaders.more', { count: rows.length - SHOWN })}</Button></div>
          )}
          {value.version && !rows.find(r => r.id === value.version)?.stable && <p className="small">{t('loaders.testHint')}</p>}
        </>
      )}
    </div>
  )
}
