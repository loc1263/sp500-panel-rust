// Configuración de Astro: sitio estático (se publica en GitHub Pages).
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import { defineConfig } from 'astro/config';

// SITE_URL y SITE_BASE los define el workflow de GitHub Actions según el repositorio.
export default defineConfig({
  site: process.env.SITE_URL ?? 'http://localhost:4321',
  base: process.env.SITE_BASE ?? '/',
  output: 'static',
  trailingSlash: 'always',
  devToolbar: { enabled: false },
  build: { format: 'directory' },
});
