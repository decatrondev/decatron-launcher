import { useTranslation } from 'react-i18next'
import { Badge, Button, EmptyState, Notice } from '@launcher/ui/react'
import type { View } from '../App'
import { api } from '../api'
import { formatMb, useStore } from '../store'
import { useTasks } from '../tasks'
import { useVersionInstall } from '../install'
import { CubeIcon, FolderIcon } from '../shell/icons'
import { showInstanceList } from './Instances'

/** Inicio: portada grande con la instancia elegida. Sin instancias, explica qué son. */
export function Home({ onGo }: { onGo: (v: View) => void }) {
  const { t, i18n } = useTranslation()
  const { instances, selected, setFocus } = useStore()
  const tasks = useTasks()
  const installer = useVersionInstall()
  const manage = (id?: string) => { if (id) setFocus(id); else showInstanceList(); onGo('instances') }

  if (!selected) {
    const has = (instances?.length ?? 0) > 0
    return (
      <div className="view home">
        <section className="cover">
          <EmptyState icon={<CubeIcon size={32} />} title={has ? t('home.pickTitle') : t('home.emptyTitle')}
            action={<Button variant="soft" onClick={() => manage()}>{has ? t('home.pick') : t('home.goInstances')}</Button>}>
            {has ? t('home.pickBody') : t('home.emptyBody')}
          </EmptyState>
        </section>
      </div>
    )
  }

  const s = selected
  const installing = tasks.byTarget('version', s.version)?.state === 'running'
  const memory = s.memory.mode === 'fixed' ? s.memory.mb : s.autoMemoryMb
  return (
    <div className="view home">
      <section className="cover cover--instance">
        <div className="cover-card">
          <span className="ui-label">{t('home.selected')}</span>
          <h2 className="cover-name">{s.name}</h2>
          <span className="version-meta">
            <Badge>{t('instances.versionLine', { version: s.version })}</Badge>
            <Badge>{t('detail.vanilla')}</Badge>
            {memory && <Badge>{t('home.memory', { size: formatMb(memory, i18n.language) })}</Badge>}
            {installing && <Badge>{t('instances.installing')}</Badge>}
          </span>
          {!s.versionInstalled && !installing && (
            <Notice tone="warn" title={t('detail.missingTitle', { version: s.version })}>
              {t('detail.missingBody')}{' '}
              <Button size="sm" variant="soft" onClick={() => installer.install(s.version)} disabled={installer.checking === s.version}>
                {installer.checking === s.version ? t('versions.checking') : t('instances.installVersion')}
              </Button>
            </Notice>
          )}
          {installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>}
          <div className="setting-actions">
            <Button variant="soft" onClick={() => manage(s.id)}>{t('home.manage')}</Button>
            <Button variant="ghost" onClick={() => api.openInstanceDir(s.id).catch(() => {})}><FolderIcon /> {t('detail.openFolder')}</Button>
            <Button variant="ghost" onClick={() => manage()}>{t('home.change')}</Button>
          </div>
        </div>
      </section>
      {installer.modal}
    </div>
  )
}
