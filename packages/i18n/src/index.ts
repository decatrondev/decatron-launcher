import landingEs from '../locales/es/landing.json'
import landingEn from '../locales/en/landing.json'
import legalEs from '../locales/es/legal.json'
import legalEn from '../locales/en/legal.json'
import adminEs from '../locales/es/admin.json'
import adminEn from '../locales/en/admin.json'
import docsEs from '../locales/es/docs.json'
import docsEn from '../locales/en/docs.json'
import appEs from '../locales/es/app.json'
import appEn from '../locales/en/app.json'
import setupEs from '../locales/es/setup.json'
import setupEn from '../locales/en/setup.json'

// Hoy salen es y en; sumar un idioma es una carpeta más en locales/ y una línea aquí.
export const LANGS = { es: 'Español', en: 'English' } as const
export type Lang = keyof typeof LANGS

export const landing = { es: landingEs, en: landingEn } satisfies Record<Lang, unknown>
export const legal = { es: legalEs, en: legalEn } satisfies Record<Lang, unknown>
export const admin = { es: adminEs, en: adminEn } satisfies Record<Lang, unknown>
/** Documentación pública de la web (/documentacion, /docs). */
export const docs = { es: docsEs, en: docsEn } satisfies Record<Lang, unknown>
/** Textos de la app de escritorio (apps/launcher). */
export const app = { es: appEs, en: appEn } satisfies Record<Lang, unknown>
/** Textos del instalador y desinstalador (apps/setup). */
export const setup = { es: setupEs, en: setupEn } satisfies Record<Lang, unknown>
