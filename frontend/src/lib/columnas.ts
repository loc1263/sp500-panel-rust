// Definición de las columnas de las tablas del sitio.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import { urlCartera, urlFicha } from './etiquetas';
import { mult, num, pct, puntos, texto, usd } from './formato';
import type { Consenso, Empresa, GestorEnTicker, GestorResumen, Movimiento, PosicionCartera } from './tipos';

export interface Columna {
  titulo: string;
  valor: (fila: any) => unknown;
  formato?: (v: any) => string;
  alinea?: 'l' | 'r';
  recortar?: boolean;
  enlace?: (fila: any) => string;
  // Clase CSS de la celda según la fila (p. ej. color del cambio de una posición).
  clase?: (fila: any) => string;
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

// ---- Carteras de gestores (13F)
const enlaceEmisor = (e: { ticker: string | null }) => (e.ticker ? urlFicha(e.ticker) : '');
const cambioTexto = (e: { estado: string | null; variacion?: number | null }) =>
  e.estado === 'nueva' ? 'Nueva'
  : e.estado === 'aumentada' ? `▲ ${pct(e.variacion ?? null)}`
  : e.estado === 'reducida' ? `▼ ${pct(e.variacion ?? null)}`
  : e.estado === 'igual' ? '=' : '–';
const cambioClase = (e: { estado: string | null }) =>
  e.estado === 'nueva' ? 'nueva' : e.estado === 'aumentada' ? 'sube' : e.estado === 'reducida' ? 'baja' : '';

export const columnasPosiciones: Columna[] = [
  { titulo: 'Empresa', valor: (p: PosicionCartera) => p.emisor, formato: texto, alinea: 'l', recortar: true, enlace: enlaceEmisor },
  { titulo: 'Ticker', valor: (p: PosicionCartera) => p.ticker, formato: texto, alinea: 'l' },
  { titulo: 'Peso', valor: (p: PosicionCartera) => p.peso, formato: (v) => pct(v, 2) },
  { titulo: 'Valor', valor: (p: PosicionCartera) => p.valor, formato: usd },
  { titulo: 'Acciones', valor: (p: PosicionCartera) => p.acciones, formato: (v) => num(v, 0) },
  { titulo: 'Cambio', valor: (p: PosicionCartera) => cambioTexto(p), formato: texto, clase: cambioClase },
];

export const columnasGestores: Columna[] = [
  { titulo: 'Gestor', valor: (g: GestorResumen) => g.persona, formato: texto, alinea: 'l', enlace: (g: GestorResumen) => urlCartera(g.slug) },
  { titulo: 'Fondo', valor: (g: GestorResumen) => g.nombre, formato: texto, alinea: 'l', recortar: true },
  { titulo: 'Último 13F', valor: (g: GestorResumen) => g.ultimo_periodo, formato: (v) => (v as string) },
  { titulo: 'Valor', valor: (g: GestorResumen) => g.valor_total, formato: usd },
  { titulo: 'Posiciones', valor: (g: GestorResumen) => g.n_posiciones, formato: puntos },
  { titulo: 'Top 10', valor: (g: GestorResumen) => g.concentracion_top10, formato: (v) => pct(v, 0) },
  { titulo: 'En S&P 500', valor: (g: GestorResumen) => g.pct_sp500, formato: (v) => pct(v, 0) },
  {
    titulo: 'Mayores posiciones',
    valor: (g: GestorResumen) => g.top.slice(0, 4).map((t) => `${t.ticker ?? t.emisor.split(' ').slice(0, 2).join(' ')} ${pct(t.peso, 0)}`).join(' · '),
    formato: texto,
    alinea: 'l',
  },
];

export const columnasRepetidas: Columna[] = [
  { titulo: 'Empresa', valor: (r: Consenso) => r.emisor, formato: texto, alinea: 'l', recortar: true, enlace: enlaceEmisor },
  { titulo: 'Ticker', valor: (r: Consenso) => r.ticker, formato: texto, alinea: 'l' },
  { titulo: 'Gestores', valor: (r: Consenso) => r.n_gestores, formato: puntos },
  { titulo: 'Valor en total', valor: (r: Consenso) => r.valor, formato: usd },
  { titulo: 'Quiénes la tienen', valor: (r: Consenso) => r.gestores.map((g) => g.nombre).join(' · '), formato: texto, alinea: 'l', recortar: true },
];

export const columnasMovimientos13f: Columna[] = [
  { titulo: 'Empresa', valor: (m: Movimiento) => m.emisor, formato: texto, alinea: 'l', recortar: true, enlace: enlaceEmisor },
  { titulo: 'Ticker', valor: (m: Movimiento) => m.ticker, formato: texto, alinea: 'l' },
  { titulo: 'Nuevas', valor: (m: Movimiento) => m.nuevas, formato: puntos },
  { titulo: 'Aumentadas', valor: (m: Movimiento) => m.aumentadas, formato: puntos },
  { titulo: 'Reducidas', valor: (m: Movimiento) => m.reducidas, formato: puntos },
  { titulo: 'Vendidas', valor: (m: Movimiento) => m.vendidas, formato: puntos },
];

export const columnasGestoresEnEmpresa: Columna[] = [
  { titulo: 'Gestor', valor: (g: GestorEnTicker) => g.persona, formato: texto, alinea: 'l', enlace: (g: GestorEnTicker) => urlCartera(g.slug) },
  { titulo: 'Fondo', valor: (g: GestorEnTicker) => g.nombre, formato: texto, alinea: 'l', recortar: true },
  { titulo: 'Peso en su cartera', valor: (g: GestorEnTicker) => g.peso, formato: (v) => pct(v, 2) },
  { titulo: 'Cambio último trimestre', valor: (g: GestorEnTicker) => cambioTexto(g), formato: texto, clase: cambioClase },
];
