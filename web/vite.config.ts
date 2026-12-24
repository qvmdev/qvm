import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import vercel from '../vercel.json' with { type: 'json' }

// `npm run preview` sends the headers that the deployed site does, so the browser
// tests also cover the content security policy.
const headers = Object.fromEntries(vercel.headers[0].headers.map((h) => [h.key, h.value]))

export default defineConfig({
  plugins: [react()],
  // Files inlined as data: URLs would be blocked by the content security policy.
  build: { assetsInlineLimit: 0 },
  worker: { format: 'es' },
  // Example contracts and documentation live next to this folder.
  server: { fs: { allow: ['..'] } },
  preview: { headers },
})
