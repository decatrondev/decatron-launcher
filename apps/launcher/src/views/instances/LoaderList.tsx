import { useCallback, useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Modal, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type LoaderRow } from '../../api'
import { useTasks } from '../../tasks'
import { useVersionInstall } from '../../install'
import { loaderText } from '../../loaders'

/** Loaders instalados (arriba de «Versiones»): reparar o quitar. Se instalan solos al crear una instancia con loader. */
export function LoaderList() {
  const { t } = useTranslation()
  const tasks = useTasks()
  const installer = useVersionInstall()
  const [rows, setRows] = useState<LoaderRow[] | null>(null)
  const [removeAsk, setRemoveAsk] = useState<LoaderRow | null>(null)

  const load = useCallback(() => { api.installedLoaders().then(setRows).catch(() => setRows([])) }, [])
  useEffect(load, [load, tasks.finished])

  const remove = async (id: string) => {
    setRemoveAsk(null)
    try { await api.removeLoader(id); load() } catch (e) { installer.fail(errorCode(e)) }
  }

  return (
    <section className="loader-list" aria-labelledby="loaders-installed">
      <h2 id="loaders-installed">{t('loaders.installedTitle')}</h2>
      {installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>}
      {rows === null && <Progress label={t('loaders.installedLoading')} />}
      {rows?.length === 0 && <p className="muted small">{t('loaders.installedNone')}</p>}
      <ul className="version-list">
        {rows?.map(r => {
          const running = tasks.byTarget('loader', r.id)?.state === 'running'
          return (
            <li key={r.id} className="version-row">
              <div className="version-main">
                <b>{loaderText(t, r)}</b>
                <span className="version-meta">
                  <Badge>{t('instances.versionLine', { version: r.minecraft })}</Badge>
                  {r.usedBy > 0 && <Badge>{t('versions.usedBy', { count: r.usedBy })}</Badge>}
                  {running && <Badge>{t('instances.installing')}</Badge>}
                </span>
              </div>
              {!running && (
                <div className="version-actions">
                  <Button size="sm" variant="ghost" title={t('loaders.repairHint')} disabled={installer.checking === r.minecraft}
                    onClick={() => installer.install(r.minecraft, { kind: r.kind, version: r.version })}>{t('versions.repair')}</Button>
                  <Button size="sm" variant="ghost" onClick={() => setRemoveAsk(r)}>{t('versions.remove')}</Button>
                </div>
              )}
            </li>
          )
        })}
      </ul>
      {installer.modal}
      {removeAsk && (
        <Modal title={t('loaders.removeTitle', { loader: loaderText(t, removeAsk), mc: removeAsk.minecraft })} onClose={() => setRemoveAsk(null)}
          actions={<>
            <Button variant="ghost" onClick={() => setRemoveAsk(null)}>{t('versions.cancel')}</Button>
            <Button variant="primary" onClick={() => remove(removeAsk.id)}>{t('versions.remove')}</Button>
          </>}>
          <p>{t('loaders.removeBody')}</p>
          {removeAsk.usedBy > 0 && <p><b>{t('loaders.removeUsed', { count: removeAsk.usedBy })}</b></p>}
        </Modal>
      )}
    </section>
  )
}
