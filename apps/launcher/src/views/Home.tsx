import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, EmptyState, Notice } from '@launcher/ui/react'
import type { View } from '../App'
import { api } from '../api'
import { formatMb, isReady, useInstalling, useStore } from '../store'
import { useVersionInstall } from '../install'
import { LoaderBadge } from '../loaders'
import { MissingNotice } from './instances/Missing'
import { CubeIcon, FolderIcon } from '../shell/icons'
import { useAccent } from '../accent'
import { showInstanceList } from './Instances'
import { NextEvent } from './series/calendar'
import { SeriesLinks } from './series/links'
import { useSeriesLook } from './series/look'
import { openSeries } from './series/open'
import { SeriesLogo } from './series/parts'

/** Inicio: portada grande con la instancia elegida. Si es de una serie, con el aspecto que le dio el streamer. Sin instancias, explica qué son. */
export function Home({ onGo }: { onGo: (v: View) => void }) {
  const { t, i18n } = useTranslation()
  const { instances, selected, setFocus } = useStore()
  const installingOf = useInstalling()
  const installer = useVersionInstall()
  const look = useSeriesLook(selected?.series?.code)
  const style = useAccent(look?.accent)
  const [broken, setBroken] = useState<string[]>([])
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
  const installing = installingOf(s)
  const memory = s.memory.mode === 'fixed' ? s.memory.mb : s.autoMemoryMb
  const back = [look?.backgroundUrl, look?.imageUrl].find(u => u && !broken.includes(u))
  return (
    <div className="view home" style={style}>
      <section className={back ? 'cover cover--instance cover--series' : 'cover cover--instance'}>
        {back && <img className="cover-back" src={back} alt="" referrerPolicy="no-referrer" onError={() => setBroken(b => [...b, back])} />}
        <div className="cover-card">
          <div className="series-title">
            <SeriesLogo url={look?.logoUrl ?? null} size="lg" />
            <div>
              <span className="ui-label">{look ? t('home.series', { name: look.host }) : t('home.selected')}</span>
              <h2 className="cover-name">{look?.name ?? s.name}</h2>
            </div>
          </div>
          <span className="version-meta">
            <Badge>{t('instances.versionLine', { version: s.version })}</Badge>
            <LoaderBadge loader={s.loader} />
            {memory && <Badge>{t('home.memory', { size: formatMb(memory, i18n.language) })}</Badge>}
            {installing && <Badge>{t('instances.installing')}</Badge>}
          </span>
          <NextEvent events={look?.events} />
          {!isReady(s) && !installing && <MissingNotice instance={s} installer={installer} />}
          {installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>}
          <div className="setting-actions">
            {s.series && <Button variant="soft" onClick={() => { openSeries(s.series!.code); onGo('series') }}>{t('series.see')}</Button>}
            <Button variant={s.series ? 'ghost' : 'soft'} onClick={() => manage(s.id)}>{t('home.manage')}</Button>
            <Button variant="ghost" onClick={() => api.openInstanceDir(s.id).catch(() => {})}><FolderIcon /> {t('detail.openFolder')}</Button>
            <Button variant="ghost" onClick={() => manage()}>{t('home.change')}</Button>
          </div>
          {look && <SeriesLinks links={look.links} />}
          {s.gameDirEmpty && <p className="muted small">{t('detail.folderEmpty')}</p>}
        </div>
      </section>
      {installer.modal}
    </div>
  )
}
