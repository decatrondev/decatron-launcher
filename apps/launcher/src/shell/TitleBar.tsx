import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { IconButton } from '@launcher/ui/react'
import brand from '@brand'
import { close, minimize, onMaximizedChange, toggleMaximize } from '../window'
import { CloseIcon, MaxIcon, MinIcon, RestoreIcon } from './icons'

/** Barra de arriba propia: se arrastra para mover la ventana y doble clic la maximiza. */
export function TitleBar() {
  const { t } = useTranslation()
  const [max, setMax] = useState(false)
  useEffect(() => onMaximizedChange(setMax), [])

  return (
    <header className="titlebar" data-tauri-drag-region>
      <span className="titlebar-name" data-tauri-drag-region>{brand.name}</span>
      <div className="titlebar-controls">
        <IconButton label={t('window.minimize')} onClick={minimize}><MinIcon /></IconButton>
        <IconButton label={t(max ? 'window.restore' : 'window.maximize')} onClick={toggleMaximize}>
          {max ? <RestoreIcon /> : <MaxIcon />}
        </IconButton>
        <IconButton label={t('window.close')} danger onClick={close}><CloseIcon /></IconButton>
      </div>
    </header>
  )
}
