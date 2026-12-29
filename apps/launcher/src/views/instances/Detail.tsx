import { useCallback, useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Field, Modal, Notice, Segmented } from '@launcher/ui/react'
import { api, errorCode, pickPath, type ContentKind, type Instance, type InstanceOptions, type Probe } from '../../api'
import { formatMb, isReady, useInstalling, useStore } from '../../store'
import { PlayButton, useGames } from '../../games'
import { useVersionInstall } from '../../install'
import { LoaderBadge, LoaderPicker, loaderText, refOf, selectionOf, type LoaderSelection } from '../../loaders'
import { BackIcon, CheckIcon, CubeIcon, FolderIcon } from '../../shell/icons'
import { PackUpdateNotice } from '../../packup'
import { openSeries } from '../series/open'
import { MissingNotice } from './Missing'
import { InstanceContent } from './Mods'

type Ask = 'rename' | 'duplicate' | 'delete' | 'loader' | null

/** Detalle de una instancia: acciones y ajustes propios (memoria, Java, argumentos y tamaño de ventana). */
export function InstanceDetail({ instance, onBack, onExplore, onAccounts, onSeries }: { instance: Instance; onBack: () => void; onExplore: (kind: ContentKind) => void; onAccounts: () => void; onSeries: () => void }) {
  const { t, i18n } = useTranslation()
  const { reload } = useStore()
  const { showLog } = useGames()
  const installer = useVersionInstall()
  const [ask, setAsk] = useState<Ask>(null)
  const [error, setError] = useState<string | null>(null)
  const i = instance
  const installing = useInstalling()(i)

  const act = (p: Promise<unknown>, after?: () => void) => {
    setError(null)
    p.then(() => { reload(); after?.() }).catch(e => setError(errorCode(e)))
  }

  return (
    <div className="instance-detail">
      <div>
        <Button variant="ghost" size="sm" onClick={onBack}><BackIcon /> {t('detail.back')}</Button>
      </div>
      <header className="detail-head">
        <span className="instance-icon instance-icon--lg" aria-hidden="true"><CubeIcon size={30} /></span>
        <div className="detail-title">
          <h2>{i.name}</h2>
          <span className="version-meta">
            <Badge>{t('instances.versionLine', { version: i.version })}</Badge>
            <LoaderBadge loader={i.loader} />
            {i.selected && <Badge tone="accent"><CheckIcon /> {t('instances.selected')}</Badge>}
            {installing ? <Badge>{t('instances.installing')}</Badge>
              : !isReady(i) && <Badge tone="warn">{i.versionInstalled ? t('instances.loaderMissing') : t('instances.versionMissing')}</Badge>}
          </span>
        </div>
      </header>

      <div className="setting-actions">
        <PlayButton instance={i} onNeedAccount={onAccounts} />
        {!i.selected && <Button size="sm" variant="soft" onClick={() => act(api.selectInstance(i.id))}>{t('instances.select')}</Button>}
        <Button size="sm" onClick={() => setAsk('rename')}>{t('detail.rename')}</Button>
        <Button size="sm" onClick={() => setAsk('duplicate')}>{t('detail.duplicate')}</Button>
        <Button size="sm" onClick={() => act(api.openInstanceDir(i.id))}><FolderIcon /> {t('detail.openFolder')}</Button>
        <Button size="sm" onClick={() => showLog(i.id)}>{t('play.log')}</Button>
        <Button size="sm" variant="ghost" className="danger-text" onClick={() => setAsk('delete')}>{t('detail.delete')}</Button>
      </div>

      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>}
      {i.series && <Notice title={t('series.instanceTitle', { name: i.series.name })}>
        {t('series.instanceBody')} <Button size="sm" variant="soft" onClick={() => { openSeries(i.series!.code); onSeries() }}>{t('series.see')}</Button>
      </Notice>}
      {!isReady(i) && !installing && <MissingNotice instance={i} installer={installer} />}

      <div className="setting">
        <span><b>{t('detail.loader')}</b><small>{t('detail.loaderDesc')}</small></span>
        <div className="setting-actions">
          <LoaderBadge loader={i.loader} />
          {!i.series && <Button size="sm" onClick={() => setAsk('loader')} disabled={installing}>{t('detail.changeLoader')}</Button>}
        </div>
      </div>

      {i.pack && (
        <div className="setting">
          <span><b>{t('detail.importedFrom')}</b><small>{t(`detail.importedFromSource.${i.pack.source}`)}</small></span>
          <div className="setting-actions">
            <b>{i.pack.name}</b>
            {i.pack.version && <Badge>{t('import.packVersion', { version: i.pack.version })}</Badge>}
          </div>
        </div>
      )}
      {!i.series && <PackUpdateNotice key={`pack-${i.id}`} instance={i} installer={installer} />}

      <div className="setting setting--stack">
        <span><b>{t('detail.folder')}</b><small>{t('detail.folderDesc')}</small></span>
        <code className="setting-path">{i.gameDir}</code>
        {i.gameDirEmpty && <small className="muted">{t('detail.folderEmpty')}</small>}
      </div>

      <InstanceContent instance={i} onExplore={onExplore} />

      <OptionsForm key={i.id} instance={i} lang={i18n.language} />

      {ask === 'rename' && (
        <NameModal title={t('detail.renameTitle')} initial={i.name} confirm={t('detail.rename')} onClose={() => setAsk(null)}
          onSave={name => api.renameInstance(i.id, name).then(() => { reload(); setAsk(null) })} />
      )}
      {ask === 'duplicate' && (
        <NameModal title={t('detail.duplicateTitle', { name: i.name })} initial={t('detail.copyName', { name: i.name })}
          confirm={t('detail.duplicate')} note={t('detail.duplicateBody')} onClose={() => setAsk(null)}
          onSave={name => api.duplicateInstance(i.id, name).then(() => { reload(); setAsk(null) })} />
      )}
      {ask === 'delete' && (
        <Modal title={t('detail.deleteTitle', { name: i.name })} onClose={() => setAsk(null)}
          actions={<>
            <Button variant="ghost" onClick={() => setAsk(null)}>{t('versions.cancel')}</Button>
            <Button variant="primary" onClick={() => { setAsk(null); act(api.deleteInstance(i.id), onBack) }}>{t('detail.deleteConfirm')}</Button>
          </>}>
          <p>{t('detail.deleteBody')}</p>
          <p className="small">{t('detail.deleteShared')}</p>
        </Modal>
      )}
      {ask === 'loader' && (
        <LoaderModal instance={i} onClose={() => setAsk(null)} onSaved={updated => {
          setAsk(null)
          reload()
          if (!isReady(updated)) installer.install(updated.version, updated.loader && { kind: updated.loader.kind, version: updated.loader.version })
        }} />
      )}
      {installer.modal}
    </div>
  )
}

/** Cambiar o quitar el loader (Vanilla = sin loader), con el aviso de que los mods no pasan de uno a otro. */
function LoaderModal({ instance: i, onClose, onSaved }: { instance: Instance; onClose: () => void; onSaved: (i: Instance) => void }) {
  const { t } = useTranslation()
  const [sel, setSel] = useState<LoaderSelection>(() => selectionOf(i.loader))
  const onChange = useCallback((s: LoaderSelection) => setSel(s), [])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const next = refOf(sel)
  const same = next !== undefined && (next?.kind ?? null) === (i.loader?.kind ?? null) && (next?.version ?? null) === (i.loader?.version ?? null)
  const kindChanges = next !== undefined && (next?.kind ?? null) !== (i.loader?.kind ?? null)
  const save = () => {
    if (next === undefined || same) return
    setBusy(true)
    setError(null)
    api.setInstanceLoader(i.id, next).then(onSaved).catch(e => { setError(errorCode(e)); setBusy(false) })
  }
  return (
    <Modal size="wide" title={t('detail.loaderTitle', { name: i.name })} onClose={busy ? () => {} : onClose}
      actions={<>
        <Button variant="ghost" onClick={onClose} disabled={busy}>{t('versions.cancel')}</Button>
        <Button variant="primary" onClick={save} disabled={busy || next === undefined || same}>
          {busy ? t('detail.working') : next === null ? t('detail.loaderRemove') : t('detail.loaderSave')}
        </Button>
      </>}>
      <p className="small">{t('detail.loaderNow', { loader: loaderText(t, i.loader), version: i.version })}</p>
      <LoaderPicker mc={i.version} value={sel} onChange={onChange} />
      {kindChanges && <Notice tone="warn" title={t('detail.loaderWarnTitle')}>{t('detail.loaderWarnBody')}</Notice>}
      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
    </Modal>
  )
}

/** Ventana con un solo campo de nombre (renombrar y duplicar). */
function NameModal({ title, initial, confirm, note, onClose, onSave }: {
  title: string; initial: string; confirm: string; note?: string; onClose: () => void; onSave: (name: string) => Promise<void>
}) {
  const { t } = useTranslation()
  const [name, setName] = useState(initial)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const ok = name.trim().length > 0 && name.trim().length <= 48
  const save = () => {
    if (!ok || busy) return
    setBusy(true)
    setError(null)
    onSave(name).catch(e => { setError(errorCode(e)); setBusy(false) })
  }
  return (
    <Modal title={title} onClose={busy ? () => {} : onClose}
      actions={<>
        <Button variant="ghost" onClick={onClose} disabled={busy}>{t('versions.cancel')}</Button>
        <Button variant="primary" onClick={save} disabled={!ok || busy}>{busy ? t('detail.working') : confirm}</Button>
      </>}>
      <form onSubmit={e => { e.preventDefault(); save() }}>
        <Field showLabel label={t('create.name')} value={name} maxLength={48} data-autofocus onChange={e => setName(e.target.value)}
          invalid={!ok} hint={ok ? undefined : t('errors.bad_name')} />
      </form>
      {note && <p className="small">{note}</p>}
      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
    </Modal>
  )
}

type Draft = {
  memoryMode: 'auto' | 'fixed'
  memoryGb: string
  javaMode: 'global' | 'own'
  javaPath: string | null
  jvmArgs: string
  resMode: 'default' | 'custom'
  width: string
  height: string
}

const toDraft = (i: Instance): Draft => ({
  memoryMode: i.memory.mode,
  memoryGb: String(i.memory.mode === 'fixed' ? i.memory.mb / 1024 : Math.max(2, (i.autoMemoryMb ?? 2048) / 1024)),
  javaMode: i.javaPath ? 'own' : 'global',
  javaPath: i.javaPath,
  jvmArgs: i.jvmArgs,
  resMode: i.resolution ? 'custom' : 'default',
  width: String(i.resolution?.width ?? 1280),
  height: String(i.resolution?.height ?? 720),
})

const num = (s: string) => Number(s.replace(',', '.'))

/** Lo que se manda a guardar, o el primer campo que está mal. */
function fromDraft(d: Draft): { options: InstanceOptions } | { invalid: 'memory' | 'java' | 'resolution' } {
  let memory: InstanceOptions['memory'] = { mode: 'auto' }
  if (d.memoryMode === 'fixed') {
    const mb = Math.round(num(d.memoryGb) * 1024)
    if (!Number.isFinite(mb) || mb < 512 || mb > 262144) return { invalid: 'memory' }
    memory = { mode: 'fixed', mb }
  }
  if (d.javaMode === 'own' && !d.javaPath) return { invalid: 'java' }
  let resolution: InstanceOptions['resolution'] = null
  if (d.resMode === 'custom') {
    const w = num(d.width), h = num(d.height)
    const okSize = (n: number) => Number.isInteger(n) && n >= 320 && n <= 16384
    if (!okSize(w) || !okSize(h)) return { invalid: 'resolution' }
    resolution = { width: w, height: h }
  }
  return { options: { memory, javaPath: d.javaMode === 'own' ? d.javaPath : null, jvmArgs: d.jvmArgs.trim(), resolution } }
}

function OptionsForm({ instance, lang }: { instance: Instance; lang: string }) {
  const { t } = useTranslation()
  const { reload } = useStore()
  const [d, setD] = useState<Draft>(() => toDraft(instance))
  const [saved, setSaved] = useState<Draft>(() => toDraft(instance))
  const [state, setState] = useState<'idle' | 'saving' | 'saved'>('idle')
  const [error, setError] = useState<string | null>(null)
  const [probe, setProbe] = useState<Probe | null>(null)
  const set = (p: Partial<Draft>) => { setD(cur => ({ ...cur, ...p })); setState('idle') }

  useEffect(() => {
    if (d.javaMode === 'own' && d.javaPath) api.probeJava(d.javaPath).then(setProbe).catch(() => setProbe(null))
    else setProbe(null)
  }, [d.javaMode, d.javaPath])

  const result = fromDraft(d)
  const invalid = 'invalid' in result ? result.invalid : null
  const dirty = JSON.stringify(d) !== JSON.stringify(saved)

  const chooseJava = async () => {
    const file = await pickPath({ directory: false, title: t('settings.javaPick') })
    if (file) set({ javaMode: 'own', javaPath: file })
  }

  const save = async () => {
    if (!('options' in result)) return
    setState('saving')
    setError(null)
    try {
      const updated = await api.setInstanceOptions(instance.id, result.options)
      const fresh = toDraft(updated)
      setD(fresh)
      setSaved(fresh)
      setState('saved')
      reload()
    } catch (e) {
      setError(errorCode(e))
      setState('idle')
    }
  }

  const auto = instance.autoMemoryMb
  return (
    <form className="options" onSubmit={e => { e.preventDefault(); save() }}>
      <h2>{t('detail.optionsTitle')}</h2>
      <p className="muted small">{t('detail.optionsLead')}</p>

      <div className="setting setting--stack">
        <span><b>{t('detail.memory')}</b><small>{t('detail.memoryDesc')}</small></span>
        <Segmented<'auto' | 'fixed'> label={t('detail.memory')} value={d.memoryMode} onChange={v => set({ memoryMode: v })}
          options={[{ value: 'auto', label: t('detail.memoryAuto') }, { value: 'fixed', label: t('detail.memoryFixed') }]} />
        {d.memoryMode === 'auto' && (
          <small className="muted">{auto ? t('detail.memoryAutoIs', { size: formatMb(auto, lang) }) : t('detail.memoryAutoUnknown')}</small>
        )}
        {d.memoryMode === 'fixed' && (
          <Field showLabel label={t('detail.memoryGb')} type="number" inputMode="decimal" min={0.5} max={256} step={0.5} className="field-short"
            value={d.memoryGb} onChange={e => set({ memoryGb: e.target.value })} invalid={invalid === 'memory'}
            hint={invalid === 'memory' ? t('errors.bad_memory') : t('detail.memoryHint')} />
        )}
      </div>

      <div className="setting setting--stack">
        <span><b>{t('detail.java')}</b><small>{t('detail.javaDesc')}</small></span>
        <Segmented<'global' | 'own'> label={t('detail.java')} value={d.javaMode}
          onChange={v => { if (v === 'own' && !d.javaPath) chooseJava(); else set({ javaMode: v }) }}
          options={[{ value: 'global', label: t('detail.javaGlobal') }, { value: 'own', label: t('detail.javaOwn') }]} />
        {d.javaMode === 'global' && <small className="muted">{t('detail.javaGlobalNote')}</small>}
        {d.javaMode === 'own' && d.javaPath && (
          <>
            <code className="setting-path">{d.javaPath}</code>
            <div className="setting-actions"><Button size="sm" onClick={chooseJava}>{t('settings.javaChange')}</Button></div>
            <small className="muted">{probe ? t('settings.javaFound', { version: probe.version, major: probe.major }) : t('settings.javaNotFound')}</small>
          </>
        )}
      </div>

      <div className="setting setting--stack">
        <span><b>{t('detail.args')}</b><small>{t('detail.argsDesc')}</small></span>
        <Field showLabel label={t('detail.argsLabel')} value={d.jvmArgs} maxLength={2000} spellCheck={false} placeholder={t('detail.argsPlaceholder')}
          onChange={e => set({ jvmArgs: e.target.value })} hint={t('detail.argsHint')} />
      </div>

      <div className="setting setting--stack">
        <span><b>{t('detail.resolution')}</b><small>{t('detail.resolutionDesc')}</small></span>
        <Segmented<'default' | 'custom'> label={t('detail.resolution')} value={d.resMode} onChange={v => set({ resMode: v })}
          options={[{ value: 'default', label: t('detail.resDefault') }, { value: 'custom', label: t('detail.resCustom') }]} />
        {d.resMode === 'custom' && (
          <div className="res-fields">
            <Field showLabel label={t('detail.width')} type="number" min={320} max={16384} className="field-short"
              value={d.width} onChange={e => set({ width: e.target.value })} invalid={invalid === 'resolution'} />
            <span aria-hidden="true" className="muted">×</span>
            <Field showLabel label={t('detail.height')} type="number" min={320} max={16384} className="field-short"
              value={d.height} onChange={e => set({ height: e.target.value })} invalid={invalid === 'resolution'} />
          </div>
        )}
        {invalid === 'resolution' && <small className="danger-text">{t('errors.bad_resolution')}</small>}
      </div>

      {error && <Notice tone="warn" title={t('settings.failed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
      <div className="setting-actions options-save">
        <Button type="submit" variant="primary" disabled={!dirty || Boolean(invalid) || state === 'saving'}>
          {state === 'saving' ? t('detail.working') : t('detail.save')}
        </Button>
        {dirty && <Button variant="ghost" onClick={() => { setD(saved); setError(null) }}>{t('detail.discard')}</Button>}
        {state === 'saved' && !dirty && <span className="muted small" role="status"><CheckIcon /> {t('detail.saved')}</span>}
        {!dirty && state !== 'saved' && <span className="muted small">{t('detail.playNote')}</span>}
      </div>
    </form>
  )
}
