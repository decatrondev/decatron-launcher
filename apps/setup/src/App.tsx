import { useEffect, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { LANGS, type Lang } from '@launcher/i18n'
import { Button, Checkbox, IconButton, Notice, Progress as Bar, Segmented } from '@launcher/ui/react'
import brand from '@brand'
import { api, demo, errorCode, type Info, type Phase, type Plan, type Progress } from './api'

type Props = { info: Info; subscribe: (f: (p: Progress) => void) => void }

export function App({ info, subscribe }: Props) {
  const { t, i18n } = useTranslation()
  return (
    <div className="win">
      <header className="bar" data-tauri-drag-region>
        <span className="logo" aria-hidden="true" />
        <span className="bar-name" data-tauri-drag-region>{brand.name}</span>
        <IconButton label={t('window.minimize')} onClick={() => api.minimize()}><MinIcon /></IconButton>
        <IconButton label={t('window.close')} danger onClick={() => api.close()}><CloseIcon /></IconButton>
      </header>
      <main className="body">
        {info.uninstall ? <Uninstall subscribe={subscribe} /> : <Install subscribe={subscribe} />}
      </main>
      <footer className="status">
        <span>{t('version', { v: info.version })}</span>
        <Segmented label={t('language')} value={i18n.language as Lang}
          options={(Object.keys(LANGS) as Lang[]).map(l => ({ value: l, label: LANGS[l] }))} onChange={l => i18n.changeLanguage(l)} />
      </footer>
    </div>
  )
}

const START: Progress = { percent: 0, phase: 'copy' }

function Install({ subscribe }: Pick<Props, 'subscribe'>) {
  const { t } = useTranslation()
  const [step, setStep] = useState<'welcome' | 'working' | 'done' | 'error'>('welcome')
  const [shortcut, setShortcut] = useState(true)
  const [progress, setProgress] = useState(START)
  const [code, setCode] = useState('')

  const run = async () => {
    setProgress(START)
    setStep('working')
    subscribe(setProgress)
    try {
      await api.install(shortcut)
      setStep('done')
    } catch (e) {
      setCode(errorCode(e))
      setStep('error')
    }
  }
  useEffect(() => { if (demo && demo !== 'welcome') run() }, [])

  if (step === 'working') return <Working title={t('work.installing')} progress={progress} phases={['copy', 'shortcuts', 'prepare']} />
  if (step === 'error') return <Failed title={t('error.install')} code={code} onRetry={run} />
  if (step === 'done') {
    return (
      <Screen title={t('done.title')} ok actions={<Button variant="primary" onClick={() => api.launch()}>{t('done.open')}</Button>}>
        <p>{t('done.text')}</p>
      </Screen>
    )
  }
  return (
    <Screen title={t('welcome.title')} actions={<><small>{t('welcome.note')}</small><Button variant="primary" onClick={run}>{t('welcome.install')}</Button></>}>
      <p>{t('welcome.text')}</p>
      <Checkbox label={t('welcome.shortcut')} checked={shortcut} onChange={setShortcut} />
    </Screen>
  )
}

function Uninstall({ subscribe }: Pick<Props, 'subscribe'>) {
  const { t } = useTranslation()
  const [step, setStep] = useState<'plan' | 'working' | 'done' | 'error'>('plan')
  const [plan, setPlan] = useState<Plan | null>(null)
  const [remove, setRemove] = useState(false)
  const [progress, setProgress] = useState<Progress>({ percent: 0, phase: 'data' })
  const [code, setCode] = useState('')

  const fail = (e: unknown) => { setCode(errorCode(e)); setStep('error') }
  const load = async () => {
    try {
      setPlan(await api.plan())
      setStep('plan')
    } catch (e) { fail(e) }
  }
  const run = async () => {
    setProgress({ percent: 0, phase: 'data' })
    setStep('working')
    subscribe(setProgress)
    try {
      await api.uninstall(remove)
      setStep('done')
    } catch (e) { fail(e) }
  }
  useEffect(() => { load().then(() => { if (demo === 'removing' || demo === 'removed') run() }) }, [])

  if (step === 'error') return <Failed title={t('error.uninstall')} code={code} onRetry={code === 'NOT_INSTALLED' ? undefined : load} />
  if (!plan) return null
  if (step === 'working') {
    return <Working title={t('work.removing')} progress={progress} phases={plan.dataDir ? ['data', 'sessions', 'app'] : ['sessions', 'app']} keep={!remove} />
  }
  if (step === 'done') {
    const text = !plan.dataDir ? t('uninstall.doneAll') : remove ? t('uninstall.doneTrash') : t('uninstall.doneKeep', { path: plan.dataDir })
    return (
      <Screen title={t('uninstall.doneTitle')} ok actions={<Button variant="primary" onClick={() => api.close()}>{t('error.close')}</Button>}>
        <p className="selectable">{text}</p>
      </Screen>
    )
  }
  return (
    <Screen title={t('uninstall.title')} actions={
      <>
        <Button onClick={() => api.close()}>{t('uninstall.cancel')}</Button>
        {plan.running
          ? <Button variant="primary" onClick={load}>{t('uninstall.recheck')}</Button>
          : <Button variant="primary" onClick={run}>{t('uninstall.go')}</Button>}
      </>
    }>
      <p>{t('uninstall.text')}</p>
      {plan.running && <Notice title={t('uninstall.runningTitle')}>{t('uninstall.runningText')}</Notice>}
      {plan.dataDir && !plan.running && (
        <div className="choice">
          <Checkbox label={t('uninstall.remove')} checked={remove} onChange={setRemove} />
          <p>{t(remove ? 'uninstall.hintRemove' : 'uninstall.hintKeep')}</p>
          <p className="selectable">{t('uninstall.where', { path: plan.dataDir })}</p>
        </div>
      )}
    </Screen>
  )
}

function Screen({ title, ok, children, actions }: { title: string; ok?: boolean; children: ReactNode; actions: ReactNode }) {
  return (
    <section className="screen">
      <h1>{ok && <OkIcon />}{title}</h1>
      <div className="content">{children}</div>
      <div className="actions">{actions}</div>
    </section>
  )
}

function Working({ title, progress, phases, keep }: { title: string; progress: Progress; phases: Phase[]; keep?: boolean }) {
  const { t } = useTranslation()
  const at = phases.indexOf(progress.phase)
  return (
    <section className="screen">
      <h1>{title}</h1>
      <div className="content" aria-live="polite">
        <Bar value={progress.percent / 100} label={title} />
        <ul className="tasks">
          {phases.map((p, i) => (
            <li key={p} data-state={i < at || progress.percent === 100 ? 'done' : i === at ? 'now' : 'next'}>
              {i < at || progress.percent === 100 ? <CheckIcon /> : <i />}
              {t(p === 'data' && keep ? 'work.keep' : `work.${p}`)}
            </li>
          ))}
        </ul>
      </div>
    </section>
  )
}

const KNOWN = ['APP_RUNNING', 'PAYLOAD_CORRUPT', 'IO', 'TRASH', 'NOT_INSTALLED']

function Failed({ title, code, onRetry }: { title: string; code: string; onRetry?: () => void }) {
  const { t } = useTranslation()
  return (
    <Screen title={title} actions={
      <>
        <Button onClick={() => api.close()}>{t('error.close')}</Button>
        {onRetry && <Button variant="primary" onClick={onRetry}>{t('error.retry')}</Button>}
      </>
    }>
      <p role="alert">{t(`error.${KNOWN.includes(code) ? code : 'OTHER'}`)}</p>
    </Screen>
  )
}

const stroke = { fill: 'none', stroke: 'currentColor', strokeWidth: 1.4, 'aria-hidden': true } as const
const MinIcon = () => <svg width="12" height="12" viewBox="0 0 12 12" {...stroke}><path d="M2 6h8" /></svg>
const CloseIcon = () => <svg width="12" height="12" viewBox="0 0 12 12" {...stroke}><path d="M2 2l8 8M10 2l-8 8" /></svg>
const CheckIcon = () => <svg width="14" height="14" viewBox="0 0 14 14" {...stroke} strokeWidth={2}><path d="M2.5 7.5l3 3 6-7" /></svg>
const OkIcon = () => <span className="ok"><CheckIcon /></span>
