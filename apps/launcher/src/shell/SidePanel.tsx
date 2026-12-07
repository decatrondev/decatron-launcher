import { useTranslation } from 'react-i18next'
import { Button } from '@launcher/ui/react'
import type { View } from '../App'
import { PlayIcon, UserIcon } from './icons'

/** Panel fijo de la derecha: cuenta, instancia elegida, JUGAR y descargas. En L0 todo está vacío. */
export function SidePanel({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  return (
    <aside className="side" aria-label={t('panel.label')}>
      <div className="side-account">
        <span className="side-avatar" aria-hidden="true"><UserIcon size={18} /></span>
        <b className="side-account-text">{t('panel.noAccount')}</b>
        <Button variant="soft" size="sm" aria-label={t('panel.goAccountsLabel')} onClick={() => onGo('accounts')}>{t('panel.goAccounts')}</Button>
      </div>

      <span className="ui-label">{t('panel.instance')}</span>
      <b className="side-instance">{t('panel.noInstance')}</b>

      <Button variant="primary" size="lg" block disabled aria-describedby="play-blocked">
        <PlayIcon /> {t('panel.play')}
      </Button>
      <p id="play-blocked" className="side-hint">{t('panel.playBlocked')}</p>

      <div className="side-downloads">
        <span className="ui-label">{t('panel.downloads')}</span>
        <p className="side-hint">{t('panel.noDownloads')}</p>
      </div>
    </aside>
  )
}
