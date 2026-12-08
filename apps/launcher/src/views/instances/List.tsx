import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, EmptyState, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type Instance } from '../../api'
import { useStore } from '../../store'
import { useTasks } from '../../tasks'
import { useVersionInstall } from '../../install'
import { CheckIcon, CubeIcon, PlusIcon } from '../../shell/icons'
import { CreateModal } from './CreateModal'

/** «Mis instancias»: tarjetas con la versión y su estado; se abre una para ver sus ajustes. */
export function InstanceList({ onOpen }: { onOpen: (id: string) => void }) {
  const { t } = useTranslation()
  const { instances, reload } = useStore()
  const tasks = useTasks()
  const [creating, setCreating] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const installer = useVersionInstall()

  const select = (i: Instance) => {
    setError(null)
    api.selectInstance(i.id).then(reload).catch(e => setError(errorCode(e)))
  }

  const created = (i: Instance, installNow: boolean) => {
    setCreating(false)
    reload()
    if (installNow) installer.install(i.version)
  }

  return (
    <div className="instances">
      <div className="instances-toolbar">
        <Button variant="primary" onClick={() => setCreating(true)}><PlusIcon /> {t('instances.create')}</Button>
      </div>
      {error && <Notice tone="warn" title={t('versions.actionFailed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>}

      {instances === null && <Progress label={t('instances.loading')} />}
      {instances?.length === 0 && (
        <EmptyState icon={<CubeIcon size={32} />} title={t('instances.emptyTitle')}
          action={<Button variant="soft" onClick={() => setCreating(true)}>{t('instances.create')}</Button>}>
          {t('instances.emptyBody')}
        </EmptyState>
      )}

      <ul className="instance-grid">
        {instances?.map(i => {
          const task = tasks.byTarget('version', i.version)
          const installing = task?.state === 'running'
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
                {i.selected && <Badge tone="accent"><CheckIcon /> {t('instances.selected')}</Badge>}
                {installing
                  ? <Badge>{t('instances.installing')}</Badge>
                  : !i.versionInstalled && <Badge tone="warn">{t('instances.versionMissing')}</Badge>}
              </div>
              <div className="instance-actions">
                {!i.selected && <Button size="sm" variant="soft" onClick={() => select(i)}>{t('instances.select')}</Button>}
                {!i.versionInstalled && !installing && (
                  <Button size="sm" variant="ghost" onClick={() => installer.install(i.version)} disabled={installer.checking === i.version}>
                    {installer.checking === i.version ? t('versions.checking') : t('instances.installVersion')}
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
