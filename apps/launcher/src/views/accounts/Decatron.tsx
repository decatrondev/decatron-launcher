import { useCallback, useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Modal, Notice, Progress } from '@launcher/ui/react'
import brand from '@brand'
import { api, errorCode, onLoginStep, openUrl, type AccountsView, type DecatronAccount } from '../../api'
import { useAccounts } from '../../accounts'
import { useDecatronError } from './errors'

/** La cuenta de Decatron: una sola y opcional (no hace falta para jugar). */
export function Decatron() {
  const { t } = useTranslation()
  const { view, setView } = useAccounts()
  const explain = useDecatronError()
  const [open, setOpen] = useState<'login' | 'logout' | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  if (!view) return null

  const run = (work: Promise<AccountsView>) => {
    setBusy(true)
    setError(null)
    work.then(setView).catch(e => setError(errorCode(e))).finally(() => setBusy(false))
  }
  const d = view.decatron
  // Si las cuentas no se pudieron abrir, no se sabe si había una: lo explica el aviso de arriba.
  const unknown = view.problem === 'vault_locked' || view.problem === 'disk'

  return (
    <>
      <h2>{t('decatron.title')}</h2>
      {error && <Notice tone="warn" title={explain(error).title}>{explain(error).body}</Notice>}
      {d ? (
        <ul className="version-list">
          <li className="version-row account-row">
            <Avatar account={d} />
            <div className="version-main">
              <b>{d.name}</b>
              <span className="version-meta">
                {d.name.toLowerCase() !== d.login.toLowerCase() && <span>@{d.login}</span>}
                {d.problem ? <Badge tone="warn">{explain(d.problem).title}</Badge> : <Badge tone="ok">{t('decatron.connected')}</Badge>}
              </span>
              <p className="muted small">{d.problem ? explain(d.problem).body : t('decatron.purpose')}</p>
            </div>
            <div className="version-actions">
              {d.problem === 'sign_in_again' && <Button size="sm" variant="soft" disabled={busy} onClick={() => setOpen('login')}>{t('accounts.signInAgain')}</Button>}
              {d.problem && d.problem !== 'sign_in_again' && <Button size="sm" variant="soft" disabled={busy} onClick={() => run(api.renewDecatron())}>{t(busy ? 'accounts.checking' : 'accounts.check')}</Button>}
              <Button size="sm" variant="ghost" disabled={busy} onClick={() => setOpen('logout')}>{t('decatron.logout')}</Button>
            </div>
          </li>
        </ul>
      ) : !unknown && (
        <Notice title={t('decatron.emptyTitle')}>
          {t('decatron.emptyBody')} {t('decatron.purpose')}{' '}
          <Button size="sm" variant="soft" onClick={() => setOpen('login')}>{t('decatron.login')}</Button>
        </Notice>
      )}

      {open === 'login' && <LoginDecatron onClose={() => setOpen(null)} onDone={v => { setView(v); setError(null); setOpen(null) }} />}
      {open === 'logout' && (
        <Modal title={t('decatron.logoutTitle')} onClose={() => setOpen(null)}
          actions={<>
            <Button data-autofocus onClick={() => setOpen(null)}>{t('accounts.cancel')}</Button>
            <Button variant="primary" onClick={() => { setOpen(null); run(api.logoutDecatron()) }}>{t('decatron.logout')}</Button>
          </>}>
          <p>{t('decatron.logoutBody')}</p>
        </Modal>
      )}
    </>
  )
}

function Avatar({ account }: { account: DecatronAccount }) {
  const [broken, setBroken] = useState(false)
  return (
    <span className="face face--lg avatar" aria-hidden="true">
      {account.avatar && !broken
        ? <img src={account.avatar} alt="" referrerPolicy="no-referrer" onError={() => setBroken(true)} />
        : account.name.slice(0, 1).toUpperCase()}
    </span>
  )
}

/** Abre decatron.net en el navegador y espera el regreso. */
export function LoginDecatron({ onClose, onDone }: { onClose: () => void; onDone: (v: AccountsView) => void }) {
  const { t } = useTranslation()
  const explain = useDecatronError()
  const [waiting, setWaiting] = useState(false)
  const [url, setUrl] = useState<string | null>(null)
  const [checking, setChecking] = useState(false)
  const [error, setError] = useState<string | null>(null)
  // Solo cuenta la respuesta del último intento.
  const attempt = useRef(0)
  const done = useRef(onDone)
  done.current = onDone

  const start = useCallback(() => {
    const n = ++attempt.current
    setWaiting(true)
    setUrl(null)
    setChecking(false)
    setError(null)
    api.loginDecatron({
      doneTitle: t('login.pageDone', { brand: brand.name }),
      failedTitle: t('login.pageFailed'),
      body: t('login.pageBody', { brand: brand.name }),
    }).then(v => { if (n === attempt.current) done.current(v) })
      .catch(e => { if (n === attempt.current) { setWaiting(false); setError(errorCode(e)) } })
  }, [t])

  useEffect(() => onLoginStep(s => { if (s.step === 'browser') setUrl(s.url); else if (s.step === 'checking') setChecking(true) }), [])
  // Al cerrar la ventana se deja de esperar.
  useEffect(() => () => { attempt.current++; api.cancelLogin().catch(() => {}) }, [])

  return (
    <Modal title={t('decatron.loginTitle')} onClose={onClose}
      actions={<>
        <Button variant="ghost" onClick={onClose}>{t('accounts.cancel')}</Button>
        {!waiting && <Button variant="primary" data-autofocus onClick={start}>{t('login.useBrowser')}</Button>}
        {waiting && url && !checking && <Button variant="soft" onClick={() => openUrl(url)}>{t('login.openAgain')}</Button>}
      </>}>
      {error && <Notice tone="warn" title={explain(error).title}>{explain(error).body}</Notice>}
      <p>{t(waiting ? 'decatron.loginWaiting' : 'decatron.loginBody')}</p>
      <p>{t('decatron.loginNeed')}</p>
      {waiting && (
        <>
          <p role="status">{t(checking ? 'decatron.checking' : url ? 'login.waiting' : 'login.starting')}</p>
          <Progress label={t('login.waiting')} />
        </>
      )}
    </Modal>
  )
}
