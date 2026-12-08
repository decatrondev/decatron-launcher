import { useCallback, useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Field, Modal, Notice, Progress, Segmented } from '@launcher/ui/react'
import { api, errorCode, type Instance, type LoaderRow, type VersionKind, type VersionList } from '../../api'
import { CheckIcon, SearchIcon } from '../../shell/icons'
import { LoaderPicker, refOf, type LoaderSelection } from '../../loaders'

type Filter = 'release' | 'snapshot' | 'old'
const inFilter = (k: VersionKind, f: Filter) =>
  f === 'release' ? k === 'release' : f === 'snapshot' ? k === 'snapshot' : k === 'old_beta' || k === 'old_alpha'
const SHOWN = 60

/** Nueva instancia: nombre, versión y loader. Lo que falte se instala al crear (con la ventana de Java). */
export function CreateModal({ onClose, onCreated }: { onClose: () => void; onCreated: (i: Instance) => void }) {
  const { t } = useTranslation()
  const [list, setList] = useState<VersionList | null>(null)
  const [loadError, setLoadError] = useState<string | null>(null)
  const [filter, setFilter] = useState<Filter>('release')
  const [search, setSearch] = useState('')
  const [version, setVersion] = useState<string | null>(null)
  const [name, setName] = useState('')
  const [nameTouched, setNameTouched] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [saving, setSaving] = useState(false)
  const [loaderSel, setLoaderSel] = useState<LoaderSelection>({ choice: 'vanilla', version: null })
  const [installedLoaders, setInstalledLoaders] = useState<LoaderRow[]>([])
  const onLoader = useCallback((s: LoaderSelection) => setLoaderSel(s), [])
  const loader = refOf(loaderSel)

  useEffect(() => { api.installedLoaders().then(setInstalledLoaders).catch(() => {}) }, [])

  // El nombre propuesto sigue a la versión y al loader mientras la persona no lo cambie.
  const proposed = (v: string, s: LoaderSelection) =>
    s.choice === 'vanilla' ? t('create.defaultName', { version: v }) : t('create.defaultNameLoader', { loader: t(`loaders.${s.choice}`), version: v })
  useEffect(() => {
    if (!nameTouched && version) setName(proposed(version, loaderSel))
  }, [loaderSel.choice])

  useEffect(() => {
    api.versions().then(l => {
      setList(l)
      // Se propone la última oficial (o la última instalada si no hay conexión).
      const first = l.latestRelease ?? l.versions.find(v => v.installed)?.id ?? null
      setVersion(first)
      if (first) setName(n => n || t('create.defaultName', { version: first }))
    }).catch(e => setLoadError(errorCode(e)))
  }, [t])

  const rows = useMemo(() => {
    if (!list) return []
    const q = search.trim().toLowerCase()
    return list.versions.filter(v => (q ? v.id.toLowerCase().includes(q) : inFilter(v.kind, filter)))
  }, [list, filter, search])

  const pick = (id: string) => {
    setVersion(id)
    if (!nameTouched) setName(proposed(id, loaderSel))
  }

  const chosen = list?.versions.find(v => v.id === version)
  const nameOk = name.trim().length > 0 && name.trim().length <= 48
  const offlineMissing = list?.source === 'offline' && chosen && !chosen.installed
  const loaderReady = !loader || installedLoaders.some(r => r.kind === loader.kind && r.version === loader.version && r.minecraft === version)
  const toInstall = Boolean(chosen && (!chosen.installed || !loaderReady))

  const create = async () => {
    if (!version || !nameOk || loader === undefined) return
    setSaving(true)
    setError(null)
    try {
      const i = await api.createInstance(name, version, loader)
      onCreated(i)
    } catch (e) {
      setError(errorCode(e))
      setSaving(false)
    }
  }

  return (
    <Modal size="wide" title={t('create.title')} onClose={onClose}
      actions={<>
        <Button variant="ghost" onClick={onClose}>{t('create.cancel')}</Button>
        <Button variant="primary" onClick={create} disabled={!version || !nameOk || saving || Boolean(offlineMissing) || loader === undefined}>
          {toInstall ? t('create.createAndInstall') : t('create.create')}
        </Button>
      </>}>
      <Field showLabel label={t('create.name')} value={name} maxLength={48} data-autofocus
        onChange={e => { setName(e.target.value); setNameTouched(true) }}
        invalid={!nameOk} hint={nameOk ? t('create.nameHint') : t('errors.bad_name')} />

      <div className="create-versions">
        <span className="ui-field-label">{version ? t('create.versionChosen', { version }) : t('create.version')}</span>
        <div className="versions-toolbar">
          <Field label={t('versions.search')} placeholder={t('versions.search')} icon={<SearchIcon size={16} />}
            value={search} onChange={e => setSearch(e.target.value)} className="versions-search" />
          <Segmented<Filter> label={t('versions.filter')} value={filter} onChange={setFilter}
            options={[
              { value: 'release', label: t('versions.release') },
              { value: 'snapshot', label: t('versions.snapshot') },
              { value: 'old', label: t('versions.old') },
            ]} />
        </div>
        {loadError && <Notice tone="warn" title={t('versions.loadFailed')}>{t(`errors.${loadError}`, { defaultValue: t('errors.internal') })}</Notice>}
        {list?.source === 'offline' && <Notice tone="warn" title={t('versions.offlineTitle')}>{t('create.offline')}</Notice>}
        {!list && !loadError && <Progress label={t('versions.loading')} />}
        {list && rows.length === 0 && <p className="muted small">{t('versions.none')}</p>}
        <div className="pick-list" role="radiogroup" aria-label={t('create.version')}>
          {rows.slice(0, SHOWN).map(v => (
            <button key={v.id} type="button" role="radio" aria-checked={v.id === version} className="pick-item" onClick={() => pick(v.id)}>
              <b>{v.id}</b>
              {v.id === list?.latestRelease && <Badge tone="accent">{t('versions.latest')}</Badge>}
              {v.installed && <Badge tone="ok"><CheckIcon /> {t('versions.installed')}</Badge>}
            </button>
          ))}
        </div>
        {rows.length > SHOWN && <p className="muted small">{t('create.moreHint', { count: rows.length - SHOWN })}</p>}
      </div>

      <LoaderPicker mc={version} value={loaderSel} onChange={onLoader} />

      {chosen && toInstall && list?.source !== 'offline' && (
        <p className="small">{loader
          ? t('create.willInstallLoader', { loader: t(`loaders.${loader.kind}`), version: chosen.id })
          : t('create.willInstall', { version: chosen.id })}</p>
      )}
      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
    </Modal>
  )
}
