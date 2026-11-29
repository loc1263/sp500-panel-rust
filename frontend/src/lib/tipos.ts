// Tipos del contrato de datos que genera el backend (backend/analisis/exportar.py).
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

export type N = number | null;

export interface Parametros {
  peso_calidad: number;
  peso_valor: number;
  grupos_calidad: string[];
  grupos_valor: string[];
  tasa_libre_riesgo: number;
  dias_bolsa_anio: number;
  min_sesiones: number;
  umbral_alerta_diaria: number;
  top_general: number;
  top_por_sector: number;
  cantidad_extremos: number;
}

export interface Meta {
  version: number;
  generado: string;
  fecha_datos: string;
  empresas: number;
  con_puntaje: number;
  tiene_carteras: boolean;
  fechas: string[];
  sectores: string[];
  parametros: Parametros;
}

export interface Empresa {
  simbolo: string;
  nombre: string;
  sector: string;
  subindustria: string;
  precio: N;
  fecha_precio: string | null;
  capitalizacion: N;
  acciones: string | null;
  ultimo_periodo: string | null;
  puntaje: N;
  calidad: N;
  valor: N;
  rank_global: N;
  rank_sector: N;
  empresas_sector: N;
  pe: N;
  ps: N;
  pb: N;
  ev_ebitda: N;
  fcf_yield: N;
  rend_dividendo: N;
  rend_recompras: N;
  rend_accionista: N;
  roe: N;
  roa: N;
  margen_bruto: N;
  margen_operativo: N;
  margen_neto: N;
  margen_fcf: N;
  deuda_neta_ebitda: N;
  cobertura_intereses: N;
  pasivos_activos: N;
  razon_corriente: N;
  crec_ingresos: N;
  crec_utilidad_op: N;
  estab_margen_op: N;
  alertas: string[];
  sesiones: N;
  retorno_1a: N;
  retorno_3a: N;
  cagr: N;
  vol: N;
  vol_1a: N;
  sharpe: N;
  max_dd: N;
  calmar: N;
  beta: N;
  corr_mercado: N;
  mov_extremos: N;
}

// Campos numéricos de una empresa (se usan para calcular medianas por sector).
export type CampoNumerico = {
  [K in keyof Empresa]: Empresa[K] extends N ? K : never;
}[keyof Empresa];

export interface Trimestre {
  fin: string;
  periodo: string;
  ingresos_q: N;
  utilidad_neta_q: N;
  margen_bruto: N;
  margen_operativo: N;
  margen_neto: N;
  margen_fcf: N;
  utilidad_neta_ttm: N;
  fcf_ttm: N;
  ebitda_ttm: N;
  deuda_neta_ebitda: N;
  razon_corriente: N;
  cobertura_intereses: N;
}

export interface ItemPerfil {
  eje: 'Calidad' | 'Valor';
  grupo: string;
  metrica: string;
  percentil: number;
}

export interface Ficha {
  simbolo: string;
  precio: { cierre: N[]; ajustado: N[] };
  trimestres: Trimestre[];
  perfil: ItemPerfil[];
}

export interface ResumenSector {
  sector: string;
  empresas: number;
  cagr: N;
  vol: N;
  sharpe: N;
  max_dd: N;
  beta: N;
}

export interface Mercado {
  referencia: { nombre: string; tasa_libre: N; fuente_tasa: string };
  indice: N[];
  caida: N[];
  sectores: ResumenSector[];
  correlacion: { sectores: string[]; matriz: N[][] };
}

// ---- Carteras de gestores (formularios 13F)
export type EstadoPosicion = 'nueva' | 'aumentada' | 'reducida' | 'igual';

export interface GestorResumen {
  id: string;
  slug: string;
  nombre: string;
  persona: string;
  cik: number;
  ultimo_periodo: string;
  presentado: string;
  vigente: boolean;
  valor_total: N;
  n_posiciones: number;
  concentracion_top10: N;
  pct_sp500: N;
  top: { ticker: string | null; emisor: string; peso: N }[];
  n_nuevas: number;
  n_vendidas: number;
}

export interface GestorEnEmisor {
  slug: string;
  nombre: string;
  peso: N;
  estado: EstadoPosicion | null;
}

export interface Consenso {
  ticker: string | null;
  emisor: string;
  valor: N;
  n_gestores: number;
  gestores: GestorEnEmisor[];
}

export interface Movimiento {
  ticker: string | null;
  emisor: string;
  nuevas: number;
  aumentadas: number;
  reducidas: number;
  vendidas: number;
}

export interface GestorEnTicker {
  slug: string;
  nombre: string;
  persona: string;
  peso: N;
  estado: EstadoPosicion | null;
}

export interface CarterasIndice {
  gestores: GestorResumen[];
  ultimo_periodo: string;
  repetidas: Consenso[];
  compras: Movimiento[];
  ventas: Movimiento[];
  por_ticker: Record<string, GestorEnTicker[]>;
}

export interface PosicionCartera {
  ticker: string | null;
  emisor: string;
  clases: string;
  valor: N;
  acciones: N;
  peso: N;
  estado: EstadoPosicion | null;
  variacion: N;
}

export interface PosicionVendida {
  ticker: string | null;
  emisor: string;
  valor_anterior: N;
}

export interface PeriodoCartera {
  periodo: string;
  presentado: string;
  valor_total: N;
  n_posiciones: number;
  n_opciones: number;
  valor_sp500: N;
  posiciones: PosicionCartera[];
  vendidas: PosicionVendida[];
}

export interface Cartera {
  id: string;
  slug: string;
  nombre: string;
  persona: string;
  vigente: boolean;
  periodos: PeriodoCartera[];
}
