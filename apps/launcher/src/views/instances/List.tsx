import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, EmptyState, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type Instance } from '../../api'
import { isReady, useInstalling, useStore } from '../../store'
import { useVersionInstall } from '../../install'
import { LoaderBadge, refFromView } from '../../loaders'
import { CheckIcon, CubeIcon, PlusIcon } from '../../shell/icons'
import { CreateModal } from './CreateModal'

/** «Mis instancias»: tarjetas con la versión y su estado; se abre una para ver sus ajustes. */
export function InstanceList({ onOpen }: { onOpen: (id: string) => void }) {
  const { t } = useTranslation()
  const { instances, reload, setImporting } = useStore()
  const installingOf = useInstalling()
  const [creating, setCreating] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const installer = useVersionInstall()

  const select = (i: Instance) => {
    setError(null)
    api.selectInstance(i.id).then(reload).catch(e => setError(errorCode(e)))
  }

  const created = (i: Instance) => {
    setCreating(false)
    reload()
    if (!i.versionInstalled || !i.loaderInstalled) installer.install(i.version, refFromView(i.loader))
  }

  return (
    <div className="instances">
      <div className="instances-toolbar">
        <Button variant="primary" onClick={() => setCreating(true)}><PlusIcon /> {t('instances.create')}</Button>
        <Button onClick={() => setImporting({})}>{t('import.open')}</Button>
      </div>
      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>}

      {instances === null && <Progress label={t('instances.loading')} />}
      {instances?.length === 0 && (
        <EmptyState icon={<CubeIcon size={32} />} title={t('instances.emptyTitle')}
          action={<span className="setting-actions"><Button variant="soft" onClick={() => setCreating(true)}>{t('instances.create')}</Button><Button variant="ghost" onClick={() => setImporting({})}>{t('import.open')}</Button></span>}>
          {t('instances.emptyBody')}
        </EmptyState>
      )}

      <ul className="instance-grid">
        {instances?.map(i => {
          const installing = installingOf(i)
          const ready = isReady(i)
          return (
            <li key={i.id} className="instance-card" data-selected={i.selected || undefined}>
              <button type="button" className="instance-open" onClick={() => onOpen(i.id)} aria-label={t('instances.openLabel', { name: i.name })}>
                <span className="instance-icon" aria-hidden="true"><CubeIcon size={22} /></span>
                <span className="instance-text">
                  <b>{i.name}</b>
                  <span className="muted small">{t('instances.versionLine', { version: i.version })}</span>
                </span>
              </button>
              <div className="instance-state">
                <LoaderBadge loader={i.loader} />
                {i.selected && <Badge tone="accent"><CheckIcon /> {t('instances.selected')}</Badge>}
                {installing
                  ? <Badge>{t('instances.installing')}</Badge>
                  : !ready && <Badge tone="warn">{i.versionInstalled ? t('instances.loaderMissing') : t('instances.versionMissing')}</Badge>}
              </div>
              <div className="instance-actions">
                {!i.selected && <Button size="sm" variant="soft" onClick={() => select(i)}>{t('instances.select')}</Button>}
                {!ready && !installing && (
                  <Button size="sm" variant="ghost" onClick={() => installer.install(i.version, refFromView(i.loader))} disabled={installer.checking === i.version}>
                    {installer.checking === i.version ? t('versions.checking') : i.loader ? t('instances.install') : t('instances.installVersion')}
                  </Button>
                )}
                <Button size="sm" variant="ghost" onClick={() => onOpen(i.id)}>{t('instances.manage')}</Button>
              </div>
            </li>
          )
        })}
      </ul>

      {creating && <CreateModal onClose={() => setCreating(false)} onCreated={created} />}
      {installer.modal}
    </div>
  )
}
