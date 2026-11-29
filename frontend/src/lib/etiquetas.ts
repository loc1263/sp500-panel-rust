// Textos legibles de las métricas y de los avisos sobre los datos.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import { base } from './url';

// Nombre de cada métrica del perfil frente al sector (la clave es la columna que usa el backend).
export const METRICAS: Record<string, string> = {
  ROE: 'ROE',
  ROA: 'ROA',
  OperatingMargin: 'Margen operativo',
  FCFMargin: 'Margen FCF',
  NetMargin: 'Margen neto',
  PretaxMargin: 'Margen antes de impuestos',
  NetDebtToEBITDA: 'Deuda neta / EBITDA',
  InterestCoverage: 'Cobertura de intereses',
  LiabilitiesToAssets: 'Pasivos / activos',
  EquityToAssets: 'Patrimonio / activos',
  Crec_Ingresos_TTM: 'Crec. ingresos',
  Crec_UtilidadOp_TTM: 'Crec. utilidad operativa',
  Crec_Utilidad_TTM: 'Crec. utilidad neta',
  Estab_MargenOp: 'Estabilidad del margen operativo',
  Estab_MargenNeto: 'Estabilidad del margen neto',
  PE: 'P/E',
  EV_EBITDA: 'EV/EBITDA',
  PS: 'P/S',
  PB: 'P/B',
  FCFYield: 'FCF yield',
  RendimientoAccionista: 'Rend. al accionista',
};

export const AVISOS_ACCIONES: Record<string, string> = {
  sin_acciones:
    'No hay dato de acciones en circulación (típico de empresas con varias clases de acciones): no se calcula capitalización ni múltiplos.',
  inconsistente:
    'Las acciones de la portada del informe no coinciden con las del balance: no se calcula capitalización ni múltiplos.',
  sin_verificar:
    'Las acciones en circulación no se pudieron cotejar con ningún otro dato; los múltiplos son orientativos.',
  promedio_diluido:
    'No hay dato de acciones en circulación (típico de empresas con varias clases de acciones): la capitalización se estima con el promedio ponderado de acciones diluidas del último trimestre, normalmente dentro de ±2 % del dato real.',
};

export const urlCartera = (slug: string) => `${base}/cartera/${encodeURIComponent(slug)}/`;

export const urlFicha = (simbolo: string) => `${base}/empresa/${encodeURIComponent(simbolo)}/`;
