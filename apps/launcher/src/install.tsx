// Instalar una versión (y su loader, si tiene): antes se mira qué Java pide; si falta, se pregunta
// (decisión del plan). Forge y NeoForge necesitan Java para terminar de instalarse, así que con ellos
// no se ofrece «solo el juego». Lo usan «Versiones», «Nueva instancia», el detalle e Inicio.
import { useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Modal } from '@launcher/ui/react'
import { api, errorCode, type JavaNeed, type LoaderRef } from './api'
import { formatBytes, javaLabel, rememberJava, rememberTaskName } from './tasks'
import { displayVersion, loaderText, needsJava } from './loaders'

export type InstallNotice = { title: string; body: string }

type Ask = { id: string; loader: LoaderRef | null; need: JavaNeed }

export function useVersionInstall() {
  const { t, i18n } = useTranslation()
  const [checking, setChecking] = useState<string | null>(null)
  const [javaAsk, setJavaAsk] = useState<Ask | null>(null)
  const [notice, setNotice] = useState<InstallNotice | null>(null)

  const fail = (code: string) => setNotice({ title: t('versions.actionFailed'), body: t(`errors.${code}`, { defaultValue: t('errors.internal') }) })

  const start = async (id: string, loader: LoaderRef | null, withJava: JavaNeed | null) => {
    setJavaAsk(null)
    try {
      if (withJava) {
        rememberJava(withJava.component, withJava.major)
        await api.installJava(withJava.component)
      }
      // Con loader, una sola tarea instala Minecraft y el loader.
      if (loader) {
        const task = await api.installLoader(id, loader)
        const name = loaderText(t, { ...loader, name: displayVersion(loader, id) })
        rememberTaskName(task, t('tasks.loader', { loader: name, mc: id }))
      } else await api.installVersion(id)
    } catch (e) { fail(errorCode(e)) }
  }

  /** Instala (o repara) Minecraft `id` y, si se pasa, su loader. */
  const install = async (id: string, loader: LoaderRef | null = null) => {
    setNotice(null)
    setChecking(id)
    try {
      const need = await api.versionJava(id)
      rememberJava(need.component, need.major)
      if (need.state === 'missing') { setJavaAsk({ id, loader, need }); return }
      const java = javaLabel(need.major)
      if (need.state === 'unavailable') {
        // Sin Java, Forge y NeoForge no pueden terminar: no se empieza.
        if (needsJava(loader)) { setNotice({ title: t('java.loaderUnavailableTitle', { java }), body: t('java.loaderUnavailableBody') }); return }
        setNotice({ title: t('java.unavailableTitle', { java }), body: t('java.unavailableBody') })
      }
      if (need.state === 'manual_older' || need.state === 'manual_broken' || need.state === 'manual_newer') {
        setNotice({ title: t(`java.${need.state}Title`, { java, found: javaLabel(need.manualMajor) }), body: t(`java.${need.state}Body`) })
        if (need.state === 'manual_broken' && needsJava(loader)) return
      }
      await start(id, loader, null)
    } catch (e) {
      fail(errorCode(e))
    } finally {
      setChecking(null)
    }
  }

  const ask = javaAsk
  const loaderName = ask?.loader ? t(`loaders.${ask.loader.kind}`) : ''
  const modal: ReactNode = ask && (
    <Modal title={t('java.missingTitle', { java: javaLabel(ask.need.major), id: ask.id })} onClose={() => setJavaAsk(null)}
      actions={needsJava(ask.loader) ? <>
        <Button variant="ghost" onClick={() => setJavaAsk(null)}>{t('versions.cancel')}</Button>
        <Button variant="primary" onClick={() => start(ask.id, ask.loader, ask.need)}>{t('java.installWithLoader', { loader: loaderName })}</Button>
      </> : <>
        <Button variant="ghost" onClick={() => start(ask.id, ask.loader, null)}>{t('java.onlyGame')}</Button>
        <Button variant="primary" onClick={() => start(ask.id, ask.loader, ask.need)}>{t('java.installBoth')}</Button>
      </>}>
      <p>{needsJava(ask.loader)
        ? t('java.loaderNeedsJava', { java: javaLabel(ask.need.major), loader: loaderName, id: ask.id })
        : t('java.missingBody', { java: javaLabel(ask.need.major), id: ask.id })}</p>
      <p>{ask.need.offerSize
        ? t('java.size', { size: formatBytes(ask.need.offerSize, i18n.language) })
        : t('java.sizeUnknown')}</p>
      {!needsJava(ask.loader) && <p className="small">{t('java.later')}</p>}
    </Modal>
  )

  return { install, checking, notice, setNotice, fail, modal }
}
