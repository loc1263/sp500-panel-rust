// Carga de los datos JSON al compilar el sitio (se leen de src/data, copiados desde el backend).
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Cartera, CarterasIndice, Empresa, Ficha, Mercado, Meta } from './tipos';
import { validarCartera, validarCarteras, validarFicha, validarMeta } from './validar';

const VERSION_ESPERADA = 1;
const carpeta = join(process.cwd(), 'src', 'data');

function leer<T>(ruta: string): T {
  return JSON.parse(readFileSync(join(carpeta, ruta), 'utf-8')) as T;
}

export const meta = leer<Meta>('meta.json');
if (meta.version !== VERSION_ESPERADA) {
  throw new Error(`Versión del contrato de datos ${meta.version}; el frontend espera ${VERSION_ESPERADA}.`);
}

export const empresas = leer<Empresa[]>('empresas.json');
export const mercado = leer<Mercado>('mercado.json');
validarMeta(meta, empresas, mercado);

// Sección de carteras (13F): solo existe si el backend la exportó.
export const carteras = meta.tiene_carteras ? leer<CarterasIndice>('carteras.json') : null;
if (carteras) validarCarteras(carteras);

export function cartera(id: string): Cartera {
  const c = leer<Cartera>(`carteras/${id}.json`);
  validarCartera(c);
  return c;
}

export function ficha(simbolo: string): Ficha {
  const f = leer<Ficha>(`fichas/${simbolo}.json`);
  validarFicha(f, meta.fechas);
  return f;
}

export function mediana(valores: (number | null)[]): number | null {
  const v = valores.filter((x): x is number => x !== null).sort((a, b) => a - b);
  if (v.length === 0) return null;
  const m = Math.floor(v.length / 2);
  return v.length % 2 ? v[m] : (v[m - 1] + v[m]) / 2;
}
