// Definición de las columnas de las tablas del sitio.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import { urlFicha } from './etiquetas';
import { mult, num, pct, puntos, texto, usd } from './formato';
import type { Empresa } from './tipos';

export interface Columna {
  titulo: string;
  valor: (fila: any) => unknown;
  formato?: (v: any) => string;
  alinea?: 'l' | 'r';
  recortar?: boolean;
  enlace?: (fila: any) => string;
}

const c = (
  titulo: string,
  valor: (e: Empresa) => unknown,
  formato?: (v: any) => string,
  extra: Partial<Columna> = {},
): Columna => ({ titulo, valor, formato, ...extra });

const simbolo = c('Símbolo', (e) => e.simbolo, texto, { alinea: 'l', enlace: (e: Empresa) => urlFicha(e.simbolo) });
const nombre = c('Empresa', (e) => e.nombre, texto, { alinea: 'l', recortar: true });
const sector = c('Sector', (e) => e.sector, texto, { alinea: 'l' });

export const columnasScreening: Columna[] = [
  c('#', (e) => e.rank_global, puntos),
  simbolo,
  nombre,
  sector,
  c('Cap.', (e) => e.capitalizacion, usd),
  c('Calidad', (e) => e.calidad, puntos),
  c('Valor', (e) => e.valor, puntos),
  c('Puntaje', (e) => e.puntaje, puntos),
  c('ROE', (e) => e.roe, pct),
  c('Marg. op.', (e) => e.margen_operativo, pct),
  c('DN/EBITDA', (e) => e.deuda_neta_ebitda, mult),
  c('Crec. ing.', (e) => e.crec_ingresos, pct),
  c('P/E', (e) => e.pe, mult),
  c('EV/EBITDA', (e) => e.ev_ebitda, mult),
  c('FCF yield', (e) => e.fcf_yield, pct),
  c('Revisar', (e) => e.alertas.join(' · '), texto, { alinea: 'l', recortar: true }),
];

export const columnasRiesgo: Columna[] = [
  simbolo,
  nombre,
  sector,
  c('Retorno 1A', (e) => e.retorno_1a, pct),
  c('CAGR', (e) => e.cagr, pct),
  c('Volatilidad', (e) => e.vol, pct),
  c('Sharpe', (e) => e.sharpe, num),
  c('Caída máx.', (e) => e.max_dd, pct),
  c('Beta', (e) => e.beta, num),
  c('Corr. mercado', (e) => e.corr_mercado, num),
];

export const columnasComparables: Columna[] = [
  simbolo,
  nombre,
  c('Cap.', (e) => e.capitalizacion, usd),
  c('P/E', (e) => e.pe, mult),
  c('EV/EBITDA', (e) => e.ev_ebitda, mult),
  c('FCF yield', (e) => e.fcf_yield, pct),
  c('ROE', (e) => e.roe, pct),
  c('Marg. op.', (e) => e.margen_operativo, pct),
  c('Crec. ing.', (e) => e.crec_ingresos, pct),
  c('Calidad', (e) => e.calidad, puntos),
  c('Valor', (e) => e.valor, puntos),
  c('Puntaje', (e) => e.puntaje, puntos),
];

export const columnasEmpresas: Columna[] = [
  simbolo,
  nombre,
  sector,
  c('Cap.', (e) => e.capitalizacion, usd),
  c('Precio', (e) => e.precio, (v) => num(v)),
  c('P/E', (e) => e.pe, mult),
  c('ROE', (e) => e.roe, pct),
  c('Retorno 1A', (e) => e.retorno_1a, pct),
  c('Volatilidad', (e) => e.vol, pct),
  c('Sharpe', (e) => e.sharpe, num),
  c('Calidad', (e) => e.calidad, puntos),
  c('Valor', (e) => e.valor, puntos),
  c('Puntaje', (e) => e.puntaje, puntos),
];

export const columnasMovimientos: Columna[] = [
  simbolo,
  nombre,
  c('Días con movimiento extremo', (e) => e.mov_extremos, puntos),
];

export const columnasSector: Columna[] = [
  { titulo: 'Sector', valor: (r) => r.sector, formato: texto, alinea: 'l' },
  { titulo: 'Empresas', valor: (r) => r.empresas, formato: puntos },
  { titulo: 'CAGR mediano', valor: (r) => r.cagr, formato: pct },
  { titulo: 'Volatilidad mediana', valor: (r) => r.vol, formato: pct },
  { titulo: 'Sharpe mediano', valor: (r) => r.sharpe, formato: num },
  { titulo: 'Caída máx. mediana', valor: (r) => r.max_dd, formato: pct },
  { titulo: 'Beta mediano', valor: (r) => r.beta, formato: num },
];
