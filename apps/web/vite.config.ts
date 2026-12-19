import path from 'node:path'
import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

// https://vite.dev/config/
export default defineConfig({
  plugins: [vue(), tailwindcss()],
  resolve: {
    alias: {
      '@': path.resolve(import.meta.dirname, './src'),
    },
  },
  server: {
    proxy: {
      '/api': {
        target: process.env.VITE_NEX_API_URL || 'http://127.0.0.1:47823',
        changeOrigin: true,
      },
    },
  },
  build: {
    target: 'esnext',
    minify: 'oxc',
    cssMinify: 'lightningcss',
  },
})
