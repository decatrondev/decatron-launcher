// Componentes React compartidos. Los estilos están en components.css (importarlo una vez en la app).
import type { ButtonHTMLAttributes, InputHTMLAttributes, ReactNode } from 'react'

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

type TabsProps<T extends string> = {
  label: string
  value: T
  tabs: { value: T; label: string }[]
  onChange: (v: T) => void
}

/** Pestañas de un panel (la primera es siempre «Guía»). Se mueve con las flechas, como pide el estándar. */
export function Tabs<T extends string>({ label, value, tabs, onChange }: TabsProps<T>) {
  const move = (dir: number) => {
    const i = tabs.findIndex(t => t.value === value)
    const next = tabs[(i + dir + tabs.length) % tabs.length]
    onChange(next.value)
    requestAnimationFrame(() => document.getElementById(`tab-${next.value}`)?.focus())
  }
  return (
    <div className="ui-tabs" role="tablist" aria-label={label}
      onKeyDown={e => { if (e.key === 'ArrowRight') move(1); if (e.key === 'ArrowLeft') move(-1) }}>
      {tabs.map(t => (
        <button key={t.value} id={`tab-${t.value}`} type="button" role="tab" aria-selected={t.value === value}
          aria-controls={`panel-${t.value}`} tabIndex={t.value === value ? 0 : -1} onClick={() => onChange(t.value)}>
          {t.label}
        </button>
      ))}
    </div>
  )
}

/** Contenido de una pestaña (une la pestaña con su panel para el lector de pantalla). */
export function TabPanel({ value, children }: { value: string; children: ReactNode }) {
  return <div id={`panel-${value}`} role="tabpanel" aria-labelledby={`tab-${value}`} className="ui-tabpanel">{children}</div>
}

type ModalProps = {
  title: string
  children: ReactNode
  actions: ReactNode
  onClose: () => void
}

/** Ventana chica sobre la app (por ejemplo «Falta Java»). Esc la cierra; el foco queda adentro. */
export function Modal({ title, children, actions, onClose }: ModalProps) {
  return (
    <div className="ui-modal-backdrop" onMouseDown={e => { if (e.target === e.currentTarget) onClose() }}>
      <div className="ui-modal" role="dialog" aria-modal="true" aria-labelledby="ui-modal-title"
        onKeyDown={e => { if (e.key === 'Escape') onClose() }}
        ref={el => { if (el && !el.contains(document.activeElement)) el.querySelector<HTMLElement>('button')?.focus() }}>
        <h2 id="ui-modal-title">{title}</h2>
        <div className="ui-modal-body">{children}</div>
        <div className="ui-modal-actions">{actions}</div>
      </div>
    </div>
  )
}

/** Barra de avance. Sin `value` se muestra en movimiento (no se sabe cuánto falta). */
export function Progress({ value, label }: { value?: number; label: string }) {
  const pct = value === undefined ? undefined : Math.max(0, Math.min(100, Math.round(value * 100)))
  return (
    <div className={cx('ui-progress', pct === undefined && 'ui-progress--busy')} role="progressbar" aria-label={label}
      aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct}>
      <span style={pct === undefined ? undefined : { width: `${pct}%` }} />
    </div>
  )
}

type FieldProps = InputHTMLAttributes<HTMLInputElement> & { label: string; icon?: ReactNode }

/** Campo de texto con su etiqueta para el lector de pantalla (la etiqueta puede no verse). */
export function Field({ label, icon, className, ...rest }: FieldProps) {
  return (
    <label className={cx('ui-field', className)}>
      <span className="ui-sr">{label}</span>
      {icon}
      <input {...rest} />
    </label>
  )
}

/** Etiqueta corta de estado. Verde, ámbar y rojo solo para estados. */
export function Badge({ tone = 'neutral', children }: { tone?: 'neutral' | 'accent' | 'ok' | 'warn' | 'danger'; children: ReactNode }) {
  return <span className={cx('ui-badge', tone !== 'neutral' && `ui-badge--${tone}`)}>{children}</span>
}

export function Checkbox({ label, checked, onChange }: { label: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="ui-check">
      <input type="checkbox" checked={checked} onChange={e => onChange(e.target.checked)} />
      <span>{label}</span>
    </label>
  )
}
