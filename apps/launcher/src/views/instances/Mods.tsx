import { useCallback, useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Modal, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type Instance, type ModRow, type ModUpdate } from '../../api'
import { useTasks } from '../../tasks'
import { loaderText } from '../../loaders'
import { ModIcon } from '../../mods'
import { FolderIcon, SearchIcon } from '../../shell/icons'

/** Mods de la instancia (L4): encender, apagar, actualizar y quitar a la papelera. */
export function InstanceMods({ instance: i, onExplore }: { instance: Instance; onExplore: () => void }) {
  const { t } = useTranslation()
  const tasks = useTasks()
  const [rows, setRows] = useState<ModRow[] | null>(null)
  const [updates, setUpdates] = useState<ModUpdate[] | null>(null)
  const [checking, setChecking] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [removeAsk, setRemoveAsk] = useState<ModRow | null>(null)
  const installing = tasks.byTarget('mod', i.id)?.state === 'running'
  const loaderKey = i.loader ? `${i.loader.kind}:${i.loader.version}` : ''

  const load = useCallback(() => {
    api.listMods(i.id).then(setRows).catch(e => { setRows([]); setError(errorCode(e)) })
  }, [i.id])
  // Al cambiar el loader o terminar una instalación, la lista (y lo que encaja) cambia.
  useEffect(() => { setUpdates(null); load() }, [load, loaderKey, tasks.finished])

  const fail = (e: unknown) => setError(errorCode(e))
  const check = () => {
    setChecking(true)
    setError(null)
    api.modUpdates(i.id).then(setUpdates).catch(fail).finally(() => setChecking(false))
  }
  const update = (versions: string[]) => { setError(null); api.installMods(i.id, versions).then(() => setUpdates(null)).catch(fail) }
  const toggle = (r: ModRow) => { setError(null); api.setModEnabled(i.id, r.file, !r.enabled).then(load).catch(fail) }
  const remove = (r: ModRow) => { setRemoveAsk(null); setError(null); api.removeMod(i.id, r.file).then(load).catch(fail) }

  const updateOf = (r: ModRow) => updates?.find(u => u.file === r.file)
  const enabledCount = rows?.filter(r => r.enabled).length ?? 0
  return (
    <section className="instance-mods" aria-labelledby="mods-title">
      <div className="instance-mods-head">
        <h2 id="mods-title">{t('mods.title')}{rows ? ` (${rows.length})` : ''}</h2>
        <div className="setting-actions">
          <Button size="sm" variant="soft" onClick={onExplore}><SearchIcon size={16} /> {t('mods.explore')}</Button>
          {i.loader && rows && rows.some(r => r.source === 'modrinth') && (
            <Button size="sm" onClick={check} disabled={checking || installing}>{checking ? t('mods.checking') : t('mods.checkUpdates')}</Button>
          )}
          {updates && updates.length > 0 && (
            <Button size="sm" variant="primary" onClick={() => update(updates.map(u => u.versionId))} disabled={installing}>
              {t('mods.updateAll', { count: updates.length })}
            </Button>
          )}
          <Button size="sm" variant="ghost" onClick={() => api.openModsDir(i.id).catch(fail)}><FolderIcon /> {t('mods.openDir')}</Button>
        </div>
      </div>
      <p className="muted small">{t('mods.desc')}</p>

      {!i.loader && <Notice tone="warn" title={t('mods.vanillaTitle')}>{t('mods.vanillaBody')}</Notice>}
      {installing && <Notice title={t('explore.installingTitle')}>{t('explore.installingBody')}</Notice>}
      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {updates && updates.length === 0 && <Notice title={t('mods.upToDateTitle')}>{t('mods.upToDateBody')}</Notice>}
      {rows === null && <Progress label={t('mods.loading')} />}
      {rows?.length === 0 && <p className="muted small">{t('mods.none')}</p>}
      {rows && rows.some(r => r.source === 'unknown') && <Notice title={t('mods.unknownTitle')}>{t('mods.unknownBody')}</Notice>}
      {rows && rows.length > 0 && <p className="muted small">{t('mods.enabledCount', { count: enabledCount, total: rows.length })}</p>}

      <ul className="version-list">
        {rows?.map(r => {
          const up = updateOf(r)
          return (
            <li key={r.file} className={`version-row mod-row${r.enabled ? '' : ' mod-row--off'}`}>
              <ModIcon url={r.iconUrl} size={36} />
              <div className="version-main">
                <b>{r.title ?? r.file}</b>
                <span className="version-meta">
                  {r.versionNumber && <Badge>{r.versionNumber}</Badge>}
                  {!r.enabled && <Badge>{t('mods.off')}</Badge>}
                  {r.source === 'manual' && <Badge>{t('mods.manual')}</Badge>}
                  {r.fits === false && i.loader && <Badge tone="warn">{t('mods.notFit', { loader: loaderText(t, i.loader), mc: i.version })}</Badge>}
                  {up && <Badge tone="accent">{t('mods.updateTo', { version: up.versionNumber })}</Badge>}
                  {r.title && <small className="muted">{r.file}</small>}
                </span>
              </div>
              <div className="version-actions">
                {up && <Button size="sm" variant="soft" onClick={() => update([up.versionId])} disabled={installing}>{t('mods.update')}</Button>}
                <Button size="sm" variant="ghost" onClick={() => toggle(r)} disabled={installing}>{r.enabled ? t('mods.disable') : t('mods.enable')}</Button>
                <Button size="sm" variant="ghost" onClick={() => setRemoveAsk(r)} disabled={installing}>{t('versions.remove')}</Button>
              </div>
            </li>
          )
        })}
      </ul>

      {removeAsk && (
        <Modal title={t('mods.removeTitle', { name: removeAsk.title ?? removeAsk.file })} onClose={() => setRemoveAsk(null)}
          actions={<>
            <Button variant="ghost" onClick={() => setRemoveAsk(null)}>{t('versions.cancel')}</Button>
            <Button variant="primary" onClick={() => remove(removeAsk)}>{t('versions.remove')}</Button>
          </>}>
          <p>{t('mods.removeBody')}</p>
        </Modal>
      )}
    </section>
  )
}
