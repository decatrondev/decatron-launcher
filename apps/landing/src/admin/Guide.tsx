import { useTranslation } from 'react-i18next'

/** Primera pestaña de todo panel: qué hay, cómo se usa y avisos. */
export function Guide() {
  const { t } = useTranslation('admin')
  const list = (keys: string[]) => keys.map(k => <li key={k}>{t(`guide.${k}`)}</li>)
  return (
    <article className="adm-doc">
      <h1>{t('guide.title')}</h1>
      <p className="adm-lead">{t('guide.lead')}</p>
      <h2>{t('guide.whatTitle')}</h2>
      <ul>{list(['what1', 'what2'])}</ul>
      <h2>{t('guide.howTitle')}</h2>
      <ol>{list(['how1', 'how2', 'how3'])}</ol>
      <h2>{t('guide.rolesTitle')}</h2>
      <ul>{list(['roleViewer', 'roleAdmin', 'roleSuper'])}</ul>
      <h2>{t('guide.notesTitle')}</h2>
      <ul>{list(['note1', 'note2', 'note3', 'note4'])}</ul>
    </article>
  )
}
