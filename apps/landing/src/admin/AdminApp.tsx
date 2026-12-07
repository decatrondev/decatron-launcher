import { useEffect, useState } from 'react'
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom'
import { useTranslation } from 'react-i18next'
import brand from '@brand'
import { AuthProvider, useAuth } from './auth'
import { Shell } from './Shell'
import { Login } from './Login'
import { ChangePassword } from './ChangePassword'
import { Guide } from './Guide'
import { DocView } from './DocView'
import { Search } from './Search'
import { Users } from './Users'
import { Account } from './Account'
import { applyTheme, currentTheme, type Theme } from '../theme'
import './admin.css'

/** Panel `/admin`: login propio, documentos internos por rol y usuarios. Se carga aparte de la portada. */
export default function AdminApp() {
  const { t } = useTranslation('admin')
  const [theme, setTheme] = useState<Theme>(currentTheme)
  const toggleTheme = () => {
    const next: Theme = theme === 'dark' ? 'light' : 'dark'
    applyTheme(next)
    setTheme(next)
  }
  useEffect(() => { document.title = `${t('title')} · ${brand.name}` }, [t])
  return (
    <BrowserRouter>
      <AuthProvider>
        <Gate theme={theme} onToggleTheme={toggleTheme} />
      </AuthProvider>
    </BrowserRouter>
  )
}

type ThemeProps = { theme: Theme; onToggleTheme: () => void }

function Gate({ theme, onToggleTheme }: ThemeProps) {
  const { user, ready } = useAuth()
  const { t } = useTranslation('admin')
  if (!ready) return <p className="adm-loading" role="status">{t('loading')}</p>
  if (!user) return <Login theme={theme} onToggleTheme={onToggleTheme} />
  if (user.mustChangePassword) return <ChangePassword theme={theme} onToggleTheme={onToggleTheme} />
  return (
    <Routes>
      <Route path="/admin" element={<Shell theme={theme} onToggleTheme={onToggleTheme} />}>
        <Route index element={<Guide />} />
        <Route path="doc/*" element={<DocView />} />
        <Route path="search" element={<Search />} />
        <Route path="users" element={user.role === 'SUPERADMIN' ? <Users /> : <Navigate to="/admin" replace />} />
        <Route path="account" element={<Account />} />
        <Route path="*" element={<Navigate to="/admin" replace />} />
      </Route>
      <Route path="*" element={<Navigate to="/admin" replace />} />
    </Routes>
  )
}
