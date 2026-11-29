// Copia los datos JSON que genera el backend (backend/output/web) a src/data, de donde los lee el sitio al compilar.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import { cpSync, existsSync, mkdirSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const raiz = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const origen = process.env.DATOS_DIR ?? join(raiz, '..', 'backend', 'output', 'web');
const destino = join(raiz, 'src', 'data');

if (!existsSync(join(origen, 'meta.json'))) {
  console.error(`No hay datos en ${origen}.\nGenerarlos primero: cd backend && cargo run --release && python -m analisis exportar`);
  process.exit(1);
}
rmSync(destino, { recursive: true, force: true });
cpSync(origen, destino, { recursive: true });
// Copia pública de las empresas para descargar desde el sitio.
const publico = join(raiz, 'public', 'datos');
rmSync(publico, { recursive: true, force: true });
mkdirSync(publico, { recursive: true });
cpSync(join(origen, 'empresas.json'), join(publico, 'empresas.json'));
console.log(`Datos copiados: ${origen} -> ${destino}`);
