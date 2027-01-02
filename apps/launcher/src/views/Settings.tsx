import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Field, Notice, Segmented } from '@launcher/ui/react'
import { LANGS, type Lang } from '@launcher/i18n'
import { setLang } from '../i18n'
import { setThemePref, themePref, type ThemePref } from '../theme'
import { api, errorCode, onDiscordStatus, pickPath, type JavaMode, type Probe, type SettingsView } from '../api'
import { UpdateSetting } from '../updates'
import { FolderIcon } from '../shell/icons'

/** Ajustes: cada uno entra con la fase que lo hace funcionar (idioma y tema en L0; carpeta, Java y Discord en L1). */
export function Settings() {
  const { t, i18n } = useTranslation()
  const [theme, setTheme] = useState<ThemePref>(themePref)
  const [s, setS] = useState<SettingsView | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [probe, setProbe] = useState<Probe | null>(null)

  useEffect(() => { api.settings().then(setS).catch(e => setError(errorCode(e))) }, [])
  useEffect(() => onDiscordStatus(st => setS(cur => cur && { ...cur, discordStatus: st })), [])
  useEffect(() => {
    if (s?.javaMode === 'manual' && s.javaPath) api.probeJava(s.javaPath).then(setProbe).catch(() => setProbe(null))
  }, [s?.javaMode, s?.javaPath])

  const run = (p: Promise<SettingsView>) => { setError(null); p.then(setS).catch(e => setError(errorCode(e))) }
  const changeTheme = (v: ThemePref) => { setTheme(v); setThemePref(v) }

  const chooseFolder = async () => {
    const dir = await pickPath({ directory: true, title: t('settings.dataDirPick') })
    if (dir) run(api.setDataDir(dir))
  }
  const chooseJava = async () => {
    const file = await pickPath({ directory: false, title: t('settings.javaPick') })
    if (file) run(api.setJava('manual', file))
  }
  const changeJavaMode = (m: JavaMode) => {
    if (m === 'manual' && !s?.javaPath) { chooseJava(); return }
    run(api.setJava(m, null))
  }

  return (
    <div className="view narrow">
      <h1>{t('settings.title')}</h1>
      {error && <Notice tone="warn" title={t('settings.failed')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}

      <div className="setting">
        <span><b>{t('settings.language')}</b><small>{t('settings.languageDesc')}</small></span>
        <Segmented<Lang> label={t('settings.language')} value={i18n.language as Lang} onChange={setLang}
          options={Object.entries(LANGS).map(([value, label]) => ({ value: value as Lang, label }))} />
      </div>
      <div className="setting">
        <span><b>{t('settings.theme')}</b><small>{t('settings.themeDesc')}</small></span>
        <Segmented<ThemePref> label={t('settings.theme')} value={theme} onChange={changeTheme}
          options={[
            { value: 'system', label: t('settings.themeSystem') },
            { value: 'light', label: t('settings.themeLight') },
            { value: 'dark', label: t('settings.themeDark') },
          ]} />
      </div>

      {s && (
        <>
          <div className="setting setting--stack">
            <span><b>{t('settings.dataDir')}</b><small>{t('settings.dataDirDesc')}</small></span>
            <code className="setting-path">{s.dataDir}</code>
            <div className="setting-actions">
              <Button size="sm" onClick={chooseFolder} disabled={s.tasksRunning}>{t('settings.dataDirChange')}</Button>
              <Button size="sm" variant="ghost" onClick={() => api.openDataDir().catch(e => setError(errorCode(e)))}><FolderIcon /> {t('settings.dataDirOpen')}</Button>
              {s.customDataDir && <Button size="sm" variant="ghost" onClick={() => run(api.setDataDir(null))} disabled={s.tasksRunning}>{t('settings.dataDirReset')}</Button>}
            </div>
            <small className="muted">{s.tasksRunning ? t('settings.dataDirBusy') : t('settings.dataDirNote')}</small>
          </div>

          <div className="setting setting--stack">
            <span><b>{t('settings.java')}</b><small>{t('settings.javaDesc')}</small></span>
            <Segmented<JavaMode> label={t('settings.java')} value={s.javaMode} onChange={changeJavaMode}
              options={[
                { value: 'auto', label: t('settings.javaAuto') },
                { value: 'manual', label: t('settings.javaManual') },
              ]} />
            {s.javaMode === 'auto' && !s.javaAutoAvailable && (
              <Notice tone="warn" title={t('settings.javaAutoUnavailableTitle')}>{t('settings.javaAutoUnavailableBody')}</Notice>
            )}
            {s.javaMode === 'auto' && s.javaAutoAvailable && <small className="muted">{t('settings.javaAutoNote')}</small>}
            {s.javaMode === 'manual' && (
              <>
                <code className="setting-path">{s.javaPath}</code>
                <div className="setting-actions">
                  <Button size="sm" onClick={chooseJava}>{t('settings.javaChange')}</Button>
                </div>
                <small className="muted">{probe ? t('settings.javaFound', { version: probe.version, major: probe.major }) : t('settings.javaNotFound')}</small>
                <small className="muted">{t('settings.javaManualNote')}</small>
              </>
            )}
          </div>

          <MemorySetting s={s} onSave={m => run(api.setMemory(m))} />

          <div className="setting setting--stack">
            <span><b>{t('settings.minimize')}</b><small>{t('settings.minimizeDesc')}</small></span>
            <Segmented<'on' | 'off'> label={t('settings.minimize')} value={s.minimizeOnPlay ? 'on' : 'off'} onChange={v => run(api.setMinimize(v === 'on'))}
              options={[
                { value: 'on', label: t('settings.on') },
                { value: 'off', label: t('settings.off') },
              ]} />
          </div>

          <div className="setting setting--stack">
            <span><b>{t('settings.seriesNotices')}</b><small>{t('settings.seriesNoticesDesc')}</small></span>
            <Segmented<'on' | 'off'> label={t('settings.seriesNotices')} value={s.seriesNotices ? 'on' : 'off'} onChange={v => run(api.setSeriesNotices(v === 'on'))}
              options={[
                { value: 'on', label: t('settings.noticesOn') },
                { value: 'off', label: t('settings.noticesOff') },
              ]} />
            <small className="muted">{t('settings.seriesNoticesNote')}</small>
          </div>

          <div className="setting setting--stack">
            <span><b>{t('settings.discord')}</b><small>{t('settings.discordDesc')}</small></span>
            <Segmented<'on' | 'off'> label={t('settings.discord')} value={s.discord ? 'on' : 'off'} onChange={v => run(api.setDiscord(v === 'on'))}
              options={[
                { value: 'on', label: t('settings.on') },
                { value: 'off', label: t('settings.off') },
              ]} />
            <small className="muted">{t(`settings.discordStatus.${s.discordStatus}`)}</small>
          </div>
        </>
      )}
      <UpdateSetting />
      <p className="muted small">{t('settings.saved')}</p>
    </div>
  )
}

/** Memoria por defecto: «Automática» (la que sugiere Mojang para cada versión) o una cantidad fija. */
function MemorySetting({ s, onSave }: { s: SettingsView; onSave: (m: SettingsView['memory']) => void }) {
  const { t } = useTranslation()
  const [gb, setGb] = useState(String(s.memory.mode === 'fixed' ? s.memory.mb / 1024 : 4))
  const mb = Math.round(Number(gb.replace(',', '.')) * 1024)
  const ok = Number.isFinite(mb) && mb >= 512 && mb <= 262144
  const changed = s.memory.mode !== 'fixed' || s.memory.mb !== mb
  return (
    <div className="setting setting--stack">
      <span><b>{t('settings.memory')}</b><small>{t('settings.memoryDesc')}</small></span>
      <Segmented<'auto' | 'fixed'> label={t('settings.memory')} value={s.memory.mode}
        onChange={v => { if (v === 'auto') onSave({ mode: 'auto' }); else if (ok) onSave({ mode: 'fixed', mb }) }}
        options={[{ value: 'auto', label: t('detail.memoryAuto') }, { value: 'fixed', label: t('detail.memoryFixed') }]} />
      {s.memory.mode === 'auto' && <small className="muted">{t('settings.memoryAutoNote')}</small>}
      {s.memory.mode === 'fixed' && (
        <form className="setting-actions setting-inline" onSubmit={e => { e.preventDefault(); if (ok) onSave({ mode: 'fixed', mb }) }}>
          <Field showLabel label={t('detail.memoryGb')} type="number" inputMode="decimal" min={0.5} max={256} step={0.5} className="field-short"
            value={gb} onChange={e => setGb(e.target.value)} invalid={!ok} hint={ok ? t('detail.memoryHint') : t('errors.bad_memory')} />
          <Button size="sm" type="submit" disabled={!ok || !changed}>{t('detail.save')}</Button>
        </form>
      )}
    </div>
  )
}
