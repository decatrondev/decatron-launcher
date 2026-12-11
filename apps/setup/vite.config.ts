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

// `npm run dev` es solo para ver la interfaz en el navegador (?demo=…); el programa la lleva dentro.
export default defineConfig({
  plugins: [react(), brandHtml()],
  resolve: { alias: { '@brand': brandPath } },
  clearScreen: false,
  server: { port: 5196, strictPort: true },
  preview: { port: 5196, strictPort: true },
  build: { target: ['es2022', 'chrome105', 'safari15.4'] },
})
