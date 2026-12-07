import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const brandPath = fileURLToPath(new URL('../../brand.json', import.meta.url))
const brand = JSON.parse(readFileSync(brandPath, 'utf8'))

// index.html usa %BRAND_NAME%: el nombre no se escribe a mano.
const brandHtml = (): Plugin => ({
  name: 'brand-html',
  transformIndexHtml: html => html.replaceAll('%BRAND_NAME%', brand.name),
})

// Tauri abre la ventana sobre este servidor en `tauri dev`; el puerto debe ser fijo.
export default defineConfig({
  plugins: [react(), brandHtml()],
  resolve: { alias: { '@brand': brandPath } },
  clearScreen: false,
  server: { port: 5195, strictPort: true },
  preview: { port: 5195, strictPort: true },
  build: { target: ['es2022', 'chrome105', 'safari15'] },
})
