import { useTranslation } from 'react-i18next'
import brand from '@brand'

/** Lo mismo para la cuenta de Decatron; lo que no es propio de ella (disco, almacén) usa los textos comunes. */
export function useDecatronError() {
  const { t } = useTranslation()
  const common = useAccountError()
  return (code: string) => ({
    title: t(`decatronErrors.${code}.title`, { defaultValue: common(code).title }),
    body: t(`decatronErrors.${code}.body`, { defaultValue: common(code).body }),
  })
}

/** Título y explicación de un problema con una cuenta (qué pasó y cómo se arregla). */
export function useAccountError() {
  const { t } = useTranslation()
  return (code: string) => ({
    title: t(`accountErrors.${code}.title`, { defaultValue: t('accountErrors.other.title') }),
    body: t(`accountErrors.${code}.body`, { defaultValue: t('accountErrors.other.body'), contact: brand.contact }),
  })
}
