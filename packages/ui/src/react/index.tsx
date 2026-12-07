// Componentes React compartidos. Los estilos están en components.css (importarlo una vez en la app).
import type { ButtonHTMLAttributes, ReactNode } from 'react'

const cx = (...c: (string | false | undefined)[]) => c.filter(Boolean).join(' ')

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: 'primary' | 'soft' | 'ghost' | 'outline'
  size?: 'sm' | 'md' | 'lg'
  block?: boolean
}

export function Button({ variant = 'outline', size = 'md', block, className, type = 'button', ...rest }: ButtonProps) {
  return (
    <button
      type={type}
      className={cx('ui-btn', variant !== 'outline' && `ui-btn--${variant}`, size !== 'md' && `ui-btn--${size}`, block && 'ui-btn--block', className)}
      {...rest}
    />
  )
}

type IconButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { label: string; danger?: boolean }

/** Botón solo con icono: `label` es obligatorio porque es lo que lee el lector de pantalla. */
export function IconButton({ label, danger, className, type = 'button', ...rest }: IconButtonProps) {
  return <button type={type} aria-label={label} title={label} className={cx('ui-icon-btn', danger && 'ui-icon-btn--danger', className)} {...rest} />
}

export function Card({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cx('ui-card', className)}>{children}</div>
}

const InfoIcon = () => (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
    <circle cx="12" cy="12" r="9" /><path d="M12 11v6M12 7.5v.5" />
  </svg>
)

/** Aviso que explica un estado esperado (no un error): título corto y qué significa. */
export function Notice({ title, children, tone = 'info' }: { title: string; children?: ReactNode; tone?: 'info' | 'warn' }) {
  return (
    <div className={cx('ui-notice', tone === 'warn' && 'ui-notice--warn')} role="status">
      <InfoIcon />
      <div><b>{title}</b>{children && <p>{children}</p>}</div>
    </div>
  )
}

/** Vista vacía: icono, título y por qué está vacía. */
export function EmptyState({ icon, title, children, action }: { icon?: ReactNode; title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="ui-empty">
      {icon}
      <b>{title}</b>
      {children && <p>{children}</p>}
      {action}
    </div>
  )
}

type SegmentedProps<T extends string> = {
  label: string
  value: T
  options: { value: T; label: string }[]
  onChange: (v: T) => void
}

/** Elegir una opción entre pocas (idioma, tema). Es un grupo de radio accesible. */
export function Segmented<T extends string>({ label, value, options, onChange }: SegmentedProps<T>) {
  return (
    <div className="ui-segmented" role="radiogroup" aria-label={label}>
      {options.map(o => (
        <button key={o.value} type="button" role="radio" aria-checked={o.value === value} onClick={() => onChange(o.value)}>
          {o.label}
        </button>
      ))}
    </div>
  )
}
