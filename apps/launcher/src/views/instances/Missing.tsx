import { useTranslation } from 'react-i18next'
import { Button, Notice } from '@launcher/ui/react'
import type { Instance } from '../../api'
import type { useVersionInstall } from '../../install'
import { loaderText, refFromView } from '../../loaders'

/** Aviso de que falta instalar Minecraft o el loader de la instancia, con el botón para instalarlo. */
export function MissingNotice({ instance: i, installer }: { instance: Instance; installer: ReturnType<typeof useVersionInstall> }) {
  const { t } = useTranslation()
  const loaderMissing = i.versionInstalled && !i.loaderInstalled
  return (
    <Notice tone="warn" title={loaderMissing
      ? t('detail.missingLoaderTitle', { loader: loaderText(t, i.loader), version: i.version })
      : t('detail.missingTitle', { version: i.version })}>
      {loaderMissing ? t('detail.missingLoaderBody') : t('detail.missingBody')}{' '}
      <Button size="sm" variant="soft" onClick={() => installer.install(i.version, refFromView(i.loader))} disabled={installer.checking === i.version}>
        {installer.checking === i.version ? t('versions.checking') : i.loader ? t('instances.install') : t('instances.installVersion')}
      </Button>
    </Notice>
  )
}
