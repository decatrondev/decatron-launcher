import { useTranslation } from 'react-i18next'
import brand from '@brand'

/** Título y explicación de un problema con una cuenta (qué pasó y cómo se arregla). */
export function useAccountError() {
  const { t } = useTranslation()
  return (code: string) => ({
    title: t(`accountErrors.${code}.title`, { defaultValue: t('accountErrors.other.title') }),
    body: t(`accountErrors.${code}.body`, { defaultValue: t('accountErrors.other.body'), contact: brand.contact }),
  })
}
