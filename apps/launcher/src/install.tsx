// Instalar una versión: antes se mira qué Java pide; si falta, se pregunta (decisión del plan).
// Lo usan «Versiones» y «Nueva instancia».
import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Modal } from '@launcher/ui/react'
import { api, errorCode, type JavaNeed } from './api'
import { formatBytes, javaLabel, rememberJava } from './tasks'

export type InstallNotice = { title: string; body: string }

export function useVersionInstall() {
  const { t, i18n } = useTranslation()
  const [checking, setChecking] = useState<string | null>(null)
  const [javaAsk, setJavaAsk] = useState<{ id: string; need: JavaNeed } | null>(null)
  const [notice, setNotice] = useState<InstallNotice | null>(null)

  const fail = (code: string) => setNotice({ title: t('versions.actionFailed'), body: t(`errors.${code}`, { defaultValue: t('errors.internal') }) })

  const start = async (id: string, withJava: JavaNeed | null) => {
    setJavaAsk(null)
    try {
      if (withJava) {
        rememberJava(withJava.component, withJava.major)
        await api.installJava(withJava.component)
      }
      await api.installVersion(id)
    } catch (e) { fail(errorCode(e)) }
  }

  const install = async (id: string) => {
    setNotice(null)
    setChecking(id)
    try {
      const need = await api.versionJava(id)
      rememberJava(need.component, need.major)
      if (need.state === 'missing') { setJavaAsk({ id, need }); return }
      if (need.state === 'unavailable') setNotice({ title: t('java.unavailableTitle', { java: javaLabel(need.major) }), body: t('java.unavailableBody') })
      if (need.state === 'manual_older' || need.state === 'manual_broken' || need.state === 'manual_newer') {
        setNotice({ title: t(`java.${need.state}Title`, { java: javaLabel(need.major), found: javaLabel(need.manualMajor) }), body: t(`java.${need.state}Body`) })
      }
      await start(id, null)
    } catch (e) {
      fail(errorCode(e))
    } finally {
      setChecking(null)
    }
  }

  const modal: ReactNode = javaAsk && (
    <Modal title={t('java.missingTitle', { java: javaLabel(javaAsk.need.major), id: javaAsk.id })} onClose={() => setJavaAsk(null)}
      actions={<>
        <Button variant="ghost" onClick={() => start(javaAsk.id, null)}>{t('java.onlyGame')}</Button>
        <Button variant="primary" onClick={() => start(javaAsk.id, javaAsk.need)}>{t('java.installBoth')}</Button>
      </>}>
      <p>{t('java.missingBody', { java: javaLabel(javaAsk.need.major), id: javaAsk.id })}</p>
      <p>{javaAsk.need.offerSize
        ? t('java.size', { size: formatBytes(javaAsk.need.offerSize, i18n.language) })
        : t('java.sizeUnknown')}</p>
      <p className="small">{t('java.later')}</p>
    </Modal>
  )

  return { install, checking, notice, setNotice, fail, modal }
}
