import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Modal, Notice, Progress } from '@launcher/ui/react'
import brand from '@brand'
import { api, errorCode, onLoginStep, openUrl, type AccountsView, type LoginMethod, type LoginStep } from '../../api'
import { useAccountError } from './errors'

/** Entrar con Microsoft: por el navegador o, si no se puede, con un código. */
export function LoginModal({ onClose, onDone }: { onClose: () => void; onDone: (v: AccountsView) => void }) {
  const { t } = useTranslation()
  const explain = useAccountError()
  const [method, setMethod] = useState<LoginMethod | null>(null)
  const [step, setStep] = useState<LoginStep | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [copied, setCopied] = useState(false)
  // Solo cuenta la respuesta del último intento (al cambiar de método se cancela el anterior).
  const attempt = useRef(0)

  useEffect(() => onLoginStep(setStep), [])
  // Al cerrar la ventana se deja de esperar.
  useEffect(() => () => { attempt.current++; api.cancelLogin().catch(() => {}) }, [])

  const start = (m: LoginMethod) => {
    const n = ++attempt.current
    setMethod(m)
    setStep(null)
    setError(null)
    setCopied(false)
    api.login(m, {
      doneTitle: t('login.pageDone', { brand: brand.name }),
      failedTitle: t('login.pageFailed'),
      body: t('login.pageBody', { brand: brand.name }),
    }).then(v => { if (n === attempt.current) onDone(v) })
      .catch(e => { if (n === attempt.current) { setMethod(null); setError(errorCode(e)) } })
  }

  const back = () => {
    attempt.current++
    api.cancelLogin().catch(() => {})
    setMethod(null)
  }

  if (!method) {
    return (
      <Modal title={t('login.title')} onClose={onClose}
        actions={<>
          <Button variant="ghost" onClick={onClose}>{t('accounts.cancel')}</Button>
          <Button onClick={() => start('code')}>{t('login.useCode')}</Button>
          <Button variant="primary" data-autofocus onClick={() => start('browser')}>{t('login.useBrowser')}</Button>
        </>}>
        {error && <Notice tone="warn" title={explain(error).title}>{explain(error).body}</Notice>}
        <p>{t('login.body')}</p>
        <p>{t('login.which')}</p>
      </Modal>
    )
  }

  const url = step && step.step !== 'checking' ? step.url : null
  return (
    <Modal title={t('login.title')} onClose={onClose}
      actions={<>
        <Button variant="ghost" onClick={back}>{t('login.back')}</Button>
        {url && <Button variant="soft" onClick={() => openUrl(url)}>{t(method === 'browser' ? 'login.openAgain' : 'login.openPage')}</Button>}
      </>}>
      {step?.step === 'code' && (
        <>
          <p>{t('login.codeBody', { url: step.url.replace(/^https?:\/\/(www\.)?/, ''), minutes: step.minutes })}</p>
          <div className="login-code">
            <output aria-label={t('login.codeLabel')}>{step.userCode}</output>
            <Button size="sm" onClick={() => navigator.clipboard.writeText(step.userCode).then(() => setCopied(true)).catch(() => {})}>{t(copied ? 'login.copied' : 'login.copy')}</Button>
          </div>
          <Notice tone="warn" title={t('login.codeWarnTitle')}>{t('login.codeWarnBody')}</Notice>
        </>
      )}
      {step?.step === 'browser' && <p>{t('login.browserBody')}</p>}
      <p role="status">{t(!step ? 'login.starting' : step.step === 'checking' ? 'login.checking' : 'login.waiting')}</p>
      <Progress label={t('login.waiting')} />
    </Modal>
  )
}
