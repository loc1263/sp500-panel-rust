// Prefijo del sitio (GitHub Pages publica los proyectos bajo /<repositorio>/).
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

export const base = import.meta.env.BASE_URL.replace(/\/$/, '');
export const url = (ruta: string) => `${base}${ruta}`;
