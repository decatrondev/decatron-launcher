import { useCallback, useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Modal, Notice, Progress, TabPanel, Tabs } from '@launcher/ui/react'
import { api, errorCode, type ContentKind, type Instance, type ModRow, type ModUpdate, type PacksInfo } from '../../api'
import { useTasks } from '../../tasks'
import { loaderText } from '../../loaders'
import { ModIcon, ShaderModNotice, useKindText, useModInstall } from '../../mods'
import { DownIcon, FolderIcon, SearchIcon, UpIcon } from '../../shell/icons'

const KINDS: ContentKind[] = ['mod', 'resourcepack', 'shader']

/** Lo que tiene la instancia, en pestañas: mods, paquetes de recursos y shaders. */
export function InstanceContent({ instance, onExplore }: { instance: Instance; onExplore: (kind: ContentKind) => void }) {
  const { t } = useTranslation()
  const [kind, setKind] = useState<ContentKind>('mod')
  return (
    <div className="instance-content">
      <Tabs<ContentKind> label={t('content.tabsLabel')} value={kind} onChange={setKind} tabs={KINDS.map(k => ({ value: k, label: t(`content.tab.${k}`) }))} />
      <TabPanel value={kind}>
        <ContentList key={kind} kind={kind} instance={instance} onExplore={() => onExplore(kind)} />
      </TabPanel>
    </div>
  )
}

/** Lista de un tipo: activar, desactivar, ordenar (recursos), actualizar y quitar a la papelera. */
function ContentList({ kind, instance: i, onExplore }: { kind: ContentKind; instance: Instance; onExplore: () => void }) {
  const { t } = useTranslation()
  const k = useKindText(kind)
  const installer = useModInstall()
  const [info, setInfo] = useState<PacksInfo | null>(null)
  const tasks = useTasks()
  const [rows, setRows] = useState<ModRow[] | null>(null)
  const [updates, setUpdates] = useState<ModUpdate[] | null>(null)
  const [checking, setChecking] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [removeAsk, setRemoveAsk] = useState<ModRow | null>(null)
  const installing = tasks.byTarget('mod', i.id)?.state === 'running'
  const loaderKey = i.loader ? `${i.loader.kind}:${i.loader.version}` : ''

  const load = useCallback(() => {
    api.listMods(i.id, kind).then(setRows).catch(e => { setRows([]); setError(errorCode(e)) })
    if (kind !== 'mod') api.packsInfo(i.id, kind).then(setInfo).catch(() => {})
  }, [i.id, kind])
  // Al cambiar el loader o terminar una instalación, la lista (y lo que encaja) cambia.
  useEffect(() => { setUpdates(null); load() }, [load, loaderKey, tasks.finished])

  const fail = (e: unknown) => setError(errorCode(e))
  const check = () => {
    setChecking(true)
    setError(null)
    api.modUpdates(i.id, kind).then(setUpdates).catch(fail).finally(() => setChecking(false))
  }
  const update = (versions: string[]) => { setError(null); api.installMods(i.id, versions.map(versionId => ({ versionId, kind }))).then(() => setUpdates(null)).catch(fail) }
  const toggle = (r: ModRow) => { setError(null); api.setModEnabled(i.id, kind, r.file, !r.enabled).then(load).catch(fail) }
  const remove = (r: ModRow) => { setRemoveAsk(null); setError(null); api.removeMod(i.id, kind, r.file).then(load).catch(fail) }
  const move = (r: ModRow, up: boolean) => { setError(null); api.movePack(i.id, r.file, up).then(load).catch(fail) }

  const updateOf = (r: ModRow) => updates?.find(u => u.file === r.file)
  const active = rows?.filter(r => r.enabled) ?? []
  const canOrder = kind === 'resourcepack' && active.length > 1
  const canEnable = info?.canEnable ?? true
  // Los mods de una serie los pone el streamer.
  const needsLoader = kind !== 'resourcepack' && !i.loader
  const managed = kind === 'mod' && i.series !== null
  const noShaders = kind === 'shader' && i.series !== null && (needsLoader || info?.shaderMod?.state === 'missing')
  const enabledCount = rows?.filter(r => r.enabled).length ?? 0
  return (
    <section className="instance-mods" aria-labelledby="mods-title">
      <div className="instance-mods-head">
        <h2 id="mods-title">{k('mods.title')}{rows ? ` (${rows.length})` : ''}</h2>
        <div className="setting-actions">
          {!managed && !noShaders && <Button size="sm" variant="soft" onClick={onExplore}><SearchIcon size={16} /> {k('mods.explore')}</Button>}
          {!managed && !needsLoader && rows && rows.some(r => r.source === 'modrinth') && (
            <Button size="sm" onClick={check} disabled={checking || installing}>{checking ? t('mods.checking') : t('mods.checkUpdates')}</Button>
          )}
          {updates && updates.length > 0 && (
            <Button size="sm" variant="primary" onClick={() => update(updates.map(u => u.versionId))} disabled={installing}>
              {t('mods.updateAll', { count: updates.length })}
            </Button>
          )}
          <Button size="sm" variant="ghost" onClick={() => api.openModsDir(i.id, kind).catch(fail)}><FolderIcon /> {k('mods.openDir')}</Button>
        </div>
      </div>
      {!managed && <p className="muted small">{k('mods.desc')}</p>}

      {managed && <Notice title={t('series.modsTitle')}>{t('series.modsBody')}</Notice>}
      {noShaders && <Notice title={t('series.shadersTitle')}>{t('series.shadersBody')}</Notice>}
      {needsLoader && !i.series && <Notice tone="warn" title={k('mods.vanillaTitle')}>{k('mods.vanillaBody')}</Notice>}
      {info?.shaderMod && !noShaders && rows && rows.length > 0 && <ShaderModNotice need={info.shaderMod} onInstall={installing || i.series ? undefined : () => installer.open(i.id, 'mod', info.shaderMod!.project, info.shaderMod!.name)} />}
      {info && !info.canEnable && !needsLoader && <Notice title={t('content.manualTitle')}>{t('content.manualBody')}</Notice>}
      {installing && <Notice title={k('explore.installingTitle')}>{t('explore.installingBody')}</Notice>}
      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {updates && updates.length === 0 && <Notice title={t('mods.upToDateTitle')}>{k('mods.upToDateBody')}</Notice>}
      {rows === null && <Progress label={k('mods.loading')} />}
      {rows?.length === 0 && !managed && <p className="muted small">{k('mods.none')}</p>}
      {rows && rows.some(r => r.source === 'unknown') && <Notice title={k('mods.unknownTitle')}>{t('mods.unknownBody')}</Notice>}
      {rows && rows.length > 0 && canEnable && <p className="muted small">{k('mods.enabledCount', { count: enabledCount, total: rows.length })}{canOrder ? ` ${t('content.orderHint')}` : ''}</p>}

      <ul className="version-list">
        {rows?.map(r => {
          const up = updateOf(r)
          const place = active.indexOf(r)
          return (
            <li key={r.file} className={`version-row mod-row${r.enabled || !canEnable ? '' : ' mod-row--off'}`}>
              <ModIcon url={r.iconUrl} size={36} />
              <div className="version-main">
                <b>{r.title ?? r.file}</b>
                <span className="version-meta">
                  {r.versionNumber && <Badge>{r.versionNumber}</Badge>}
                  {canEnable && (kind === 'mod' ? !r.enabled && <Badge>{t('mods.off')}</Badge> : r.enabled && <Badge tone="ok">{t('content.active')}</Badge>)}
                  {r.source === 'manual' && <Badge>{t('mods.manual')}</Badge>}
                  {r.fits === false && !needsLoader && <Badge tone="warn">{k('mods.notFit', { loader: i.loader ? loaderText(t, i.loader) : '', mc: i.version })}</Badge>}
                  {up && <Badge tone="accent">{t('mods.updateTo', { version: up.versionNumber })}</Badge>}
                  {r.title && <small className="muted">{r.file}</small>}
                </span>
              </div>
              <div className="version-actions">
                {up && <Button size="sm" variant="soft" onClick={() => update([up.versionId])} disabled={installing}>{t('mods.update')}</Button>}
                {canOrder && place >= 0 && (
                  <>
                    <Button size="sm" variant="ghost" onClick={() => move(r, true)} disabled={installing || place === 0} aria-label={t('content.moveUp', { name: r.title ?? r.file })} title={t('content.up')}><UpIcon /></Button>
                    <Button size="sm" variant="ghost" onClick={() => move(r, false)} disabled={installing || place === active.length - 1} aria-label={t('content.moveDown', { name: r.title ?? r.file })} title={t('content.down')}><DownIcon /></Button>
                  </>
                )}
                {canEnable && !managed && <Button size="sm" variant="ghost" onClick={() => toggle(r)} disabled={installing}>{r.enabled ? k('mods.disable') : k('mods.enable')}</Button>}
                {!managed && <Button size="sm" variant="ghost" onClick={() => setRemoveAsk(r)} disabled={installing}>{t('versions.remove')}</Button>}
              </div>
            </li>
          )
        })}
      </ul>

      {installer.modal}
      {removeAsk && (
        <Modal title={t('mods.removeTitle', { name: removeAsk.title ?? removeAsk.file })} onClose={() => setRemoveAsk(null)}
          actions={<>
            <Button variant="ghost" onClick={() => setRemoveAsk(null)}>{t('versions.cancel')}</Button>
            <Button variant="primary" onClick={() => remove(removeAsk)}>{t('versions.remove')}</Button>
          </>}>
          <p>{k('mods.removeBody')}</p>
        </Modal>
      )}
    </section>
  )
}
