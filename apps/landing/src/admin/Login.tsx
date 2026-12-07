import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { useAuth } from './auth'
import { ApiError } from './api'
import { Center } from './Center'
import type { Theme } from '../theme'

export function Login(props: { theme: Theme; onToggleTheme: () => void }) {
  const { t } = useTranslation('admin')
  const { login } = useAuth()
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  const submit = async (e: FormEvent) => {
    e.preventDefault()
    setBusy(true)
    setError('')
    try { await login(email, password) } catch (err) { setError(err instanceof ApiError ? err.code : 'generic') }
    setBusy(false)
  }

  return (
    <Center title={t('login.title')} {...props}>
      <form className="adm-form" onSubmit={submit}>
        <p className="adm-muted">{t('login.intro')}</p>
        <label className="adm-field">{t('login.email')}
          <input className="adm-input" type="email" autoComplete="username" required value={email} onChange={e => setEmail(e.target.value)} />
        </label>
        <label className="adm-field">{t('login.password')}
          <input className="adm-input" type="password" autoComplete="current-password" required value={password} onChange={e => setPassword(e.target.value)} />
        </label>
        {error && <p className="adm-error" role="alert">{t(`errors.${error}`, t('errors.generic'))}</p>}
        <div className="adm-actions">
          <button className="adm-btn" type="submit" disabled={busy}>{t('login.submit')}</button>
          <a href="/">{t('login.back')}</a>
        </div>
      </form>
    </Center>
  )
}
