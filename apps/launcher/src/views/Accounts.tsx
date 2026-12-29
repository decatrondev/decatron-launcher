import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Card, EmptyState, Modal, Notice, Progress, TabPanel, Tabs } from '@launcher/ui/react'
import brand from '@brand'
import { api, errorCode, openUrl, type Account } from '../api'
import { Face, useAccounts } from '../accounts'
import { BookIcon, CheckIcon, PlusIcon, UserIcon } from '../shell/icons'
import { Decatron } from './accounts/Decatron'
import { LoginModal } from './accounts/LoginModal'
import { useAccountError } from './accounts/errors'

type Tab = 'guide' | 'mine'
// Se recuerda la pestaña mientras la app está abierta.
let lastTab: Tab = 'mine'

/** Donde Microsoft deja retirar el permiso que se le dio a una app. */
const CONSENT_URL = 'https://account.live.com/consent/Manage'

/** Cuentas: Microsoft para jugar y, si se quiere, la de Decatron. */
export function Accounts() {
  const { t } = useTranslation()
  const [tab, setTabState] = useState<Tab>(lastTab)
  const setTab = (v: Tab) => { lastTab = v; setTabState(v) }
  return (
    <div className="view">
      <h1>{t('accounts.title')}</h1>
      <Tabs<Tab> label={t('accounts.tabsLabel')} value={tab} onChange={setTab}
        tabs={[{ value: 'guide', label: t('accounts.tabGuide') }, { value: 'mine', label: t('accounts.tabMine') }]} />
      <TabPanel value={tab}>{tab === 'guide' ? <Guide onGo={() => setTab('mine')} /> : <Mine />}</TabPanel>
    </div>
  )
}

function Guide({ onGo }: { onGo: () => void }) {
  const { t, i18n } = useTranslation()
  const docs = (en: string, es: string) => `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? `app/${en}` : `es/app/${es}`}`
  return (
    <div className="guide">
      <p className="guide-lead">{t('accounts.guideLead')}</p>
      <Card>
        <h2>{t('accounts.guideTitle')}</h2>
        <ol className="guide-steps">
          {(['g1', 'g2', 'g3'] as const).map(s => <li key={s}>{t(`accounts.${s}`)}</li>)}
        </ol>
        <Button variant="soft" onClick={onGo}>{t('accounts.guideGo')}</Button>
      </Card>
      <Card>
        <h2>{t('accounts.manyTitle')}</h2>
        <p className="muted small">{t('accounts.manyBody')}</p>
      </Card>
      <Card>
        <h2>{t('decatron.guideTitle')}</h2>
        <p className="muted small">{t('decatron.guideBody')}</p>
        <ol className="guide-steps">
          {(['g1', 'g2', 'g3'] as const).map(s => <li key={s}>{t(`decatron.${s}`)}</li>)}
        </ol>
        <p className="muted small">{t('decatron.guideRenew')}</p>
      </Card>
      <Notice title={t('accounts.safeTitle')}>{t('accounts.safeBody')}</Notice>
      <Notice title={t('accounts.gamePassTitle')}>{t('accounts.gamePassBody')}</Notice>
      <Notice title={t('accounts.renewTitle')}>{t('accounts.renewBody')}</Notice>
      <div className="setting-actions">
        <Button variant="ghost" onClick={() => openUrl(docs('accounts.md', 'cuentas.md'))}><BookIcon size={18} /> {t('accounts.docs')}</Button>
        <Button variant="ghost" onClick={() => openUrl(docs('playing.md', 'jugar.md'))}><BookIcon size={18} /> {t('accounts.docsPlay')}</Button>
      </div>
    </div>
  )
}

function Mine() {
  const { t } = useTranslation()
  const { view, setView } = useAccounts()
  const explain = useAccountError()
  const [adding, setAdding] = useState(false)
  const [removing, setRemoving] = useState<Account | null>(null)
  const [busy, setBusy] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)

  const run = (id: string, work: ReturnType<typeof api.accounts>) => {
    setBusy(id)
    setError(null)
    work.then(setView).catch(e => setError(errorCode(e))).finally(() => setBusy(null))
  }

  return (
    <div className="accounts">
      <h2>{t('accounts.microsoft')}</h2>
      {view === null && <Progress label={t('accounts.loading')} />}
      {view?.problem && (
        <Notice tone="warn" title={explain(view.problem).title}>
          {explain(view.problem).body}{' '}
          {view.problem !== 'accounts_lost' && <Button size="sm" variant="soft" disabled={busy !== null} onClick={() => run('', api.accounts())}>{t('accounts.retry')}</Button>}
        </Notice>
      )}
      {view?.storage === 'file' && <Notice tone="warn" title={t('accounts.fileTitle')}>{t('accounts.fileBody')}</Notice>}
      {error && <Notice tone="warn" title={explain(error).title}>{explain(error).body}</Notice>}

      {view && view.accounts.length === 0 && (!view.problem || view.problem === 'accounts_lost') && (
        <EmptyState icon={<UserIcon size={32} />} title={t('accounts.emptyTitle')}
          action={<Button variant="primary" onClick={() => setAdding(true)}>{t('accounts.add')}</Button>}>
          {t('accounts.emptyBody')}
        </EmptyState>
      )}

      {view && view.accounts.length > 0 && (
        <>
          <ul className="version-list">
            {view.accounts.map(a => (
              <li key={a.id} className="version-row account-row" data-selected={a.active || undefined}>
                <Face account={a} large />
                <div className="version-main">
                  <b>{a.name}</b>
                  <span className="version-meta">
                    {a.active && <Badge tone="accent"><CheckIcon /> {t('accounts.active')}</Badge>}
                    {a.problem ? <Badge tone="warn">{explain(a.problem).title}</Badge> : <Badge tone="ok">{t('accounts.ready')}</Badge>}
                  </span>
                  {a.problem && <p className="muted small">{explain(a.problem).body}</p>}
                </div>
                <div className="version-actions">
                  {a.problem === 'sign_in_again' && <Button size="sm" variant="soft" onClick={() => setAdding(true)}>{t('accounts.signInAgain')}</Button>}
                  {a.problem && a.problem !== 'sign_in_again' && (
                    <Button size="sm" variant="soft" disabled={busy !== null} onClick={() => run(a.id, api.renewAccount(a.id))}>
                      {busy === a.id ? t('accounts.checking') : t('accounts.check')}
                    </Button>
                  )}
                  {!a.active && <Button size="sm" variant="soft" disabled={busy !== null} aria-label={t('accounts.useLabel', { name: a.name })} onClick={() => run(a.id, api.selectAccount(a.id))}>{t('accounts.use')}</Button>}
                  <Button size="sm" variant="ghost" disabled={busy !== null} aria-label={t('accounts.removeLabel', { name: a.name })} onClick={() => setRemoving(a)}>{t('accounts.remove')}</Button>
                </div>
              </li>
            ))}
          </ul>
          <div className="setting-actions"><Button variant="soft" onClick={() => setAdding(true)}><PlusIcon /> {t('accounts.addOther')}</Button></div>
        </>
      )}
      <p className="muted small">{t('accounts.privacy')}</p>

      <Decatron />

      {adding && <LoginModal onClose={() => setAdding(false)} onDone={v => { setView(v); setAdding(false) }} />}
      {removing && (
        <Modal title={t('accounts.removeTitle', { name: removing.name })} onClose={() => setRemoving(null)}
          actions={<>
            <Button data-autofocus onClick={() => setRemoving(null)}>{t('accounts.cancel')}</Button>
            <Button variant="primary" onClick={() => { run(removing.id, api.removeAccount(removing.id)); setRemoving(null) }}>{t('accounts.remove')}</Button>
          </>}>
          <p>{t('accounts.removeBody')}</p>
          <p>{t('accounts.removeConsent')}</p>
          <span><Button size="sm" variant="ghost" onClick={() => openUrl(CONSENT_URL)}>{t('accounts.removeConsentLink')}</Button></span>
        </Modal>
      )}
    </div>
  )
}
