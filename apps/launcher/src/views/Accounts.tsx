import { useTranslation } from 'react-i18next'
import { Notice } from '@launcher/ui/react'

/** Cuentas: Microsoft para jugar y Decatron para las series. En L0 solo explica por qué no se puede entrar aún. */
export function Accounts() {
  const { t } = useTranslation()
  return (
    <div className="view narrow">
      <h1>{t('accounts.title')}</h1>
      <h2>{t('accounts.microsoft')}</h2>
      <Notice title={t('accounts.microsoftWaitTitle')}>{t('accounts.microsoftWaitBody')}</Notice>
      <h2>{t('accounts.decatron')}</h2>
      <Notice title={t('accounts.decatronWaitTitle')}>{t('accounts.decatronWaitBody')}</Notice>
      <p className="muted small">{t('accounts.privacy')}</p>
    </div>
  )
}
