// Validación de los datos del backend al compilar: un cambio de forma falla el build con un mensaje claro
// en vez de producir páginas con datos rotos.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import type { Cartera, CarterasIndice, Empresa, Ficha, Mercado, Meta, Trimestre } from './tipos';

type Tipo = 'texto' | 'texto?' | 'numero?' | 'lista';

// `Record<keyof ..., Tipo>` obliga a que este esquema tenga exactamente los campos de la interfaz.
const ESQUEMA_EMPRESA: Record<keyof Empresa, Tipo> = {
  simbolo: 'texto', nombre: 'texto', sector: 'texto', subindustria: 'texto',
  precio: 'numero?', fecha_precio: 'texto?', capitalizacion: 'numero?', acciones: 'texto?', ultimo_periodo: 'texto?',
  puntaje: 'numero?', calidad: 'numero?', valor: 'numero?', rank_global: 'numero?', rank_sector: 'numero?', empresas_sector: 'numero?',
  pe: 'numero?', ps: 'numero?', pb: 'numero?', ev_ebitda: 'numero?', fcf_yield: 'numero?',
  rend_dividendo: 'numero?', rend_recompras: 'numero?', rend_accionista: 'numero?',
  roe: 'numero?', roa: 'numero?', margen_bruto: 'numero?', margen_operativo: 'numero?', margen_neto: 'numero?', margen_fcf: 'numero?',
  deuda_neta_ebitda: 'numero?', cobertura_intereses: 'numero?', pasivos_activos: 'numero?', razon_corriente: 'numero?',
  crec_ingresos: 'numero?', crec_utilidad_op: 'numero?', estab_margen_op: 'numero?',
  alertas: 'lista',
  sesiones: 'numero?', retorno_1a: 'numero?', retorno_3a: 'numero?', cagr: 'numero?', vol: 'numero?', vol_1a: 'numero?',
  sharpe: 'numero?', max_dd: 'numero?', calmar: 'numero?', beta: 'numero?', corr_mercado: 'numero?', mov_extremos: 'numero?',
};

const ESQUEMA_TRIMESTRE: Record<keyof Trimestre, Tipo> = {
  fin: 'texto', periodo: 'texto',
  ingresos_q: 'numero?', utilidad_neta_q: 'numero?', margen_bruto: 'numero?', margen_operativo: 'numero?', margen_neto: 'numero?',
  margen_fcf: 'numero?', utilidad_neta_ttm: 'numero?', fcf_ttm: 'numero?', ebitda_ttm: 'numero?',
  deuda_neta_ebitda: 'numero?', razon_corriente: 'numero?', cobertura_intereses: 'numero?',
};

function conforme(valor: unknown, tipo: Tipo): boolean {
  switch (tipo) {
    case 'texto': return typeof valor === 'string';
    case 'texto?': return valor === null || typeof valor === 'string';
    case 'numero?': return valor === null || (typeof valor === 'number' && Number.isFinite(valor));
    case 'lista': return Array.isArray(valor);
  }
}

function revisar(objeto: Record<string, unknown>, esquema: Record<string, Tipo>, donde: string, errores: string[]) {
  for (const [campo, tipo] of Object.entries(esquema)) {
    if (!(campo in objeto)) errores.push(`${donde}: falta «${campo}»`);
    else if (!conforme(objeto[campo], tipo)) errores.push(`${donde}: «${campo}» debería ser ${tipo} y es ${JSON.stringify(objeto[campo])}`);
  }
}

export function validarMeta(meta: Meta, empresas: Empresa[], mercado: Mercado): void {
  const errores: string[] = [];
  if (!Array.isArray(meta.fechas) || meta.fechas.length === 0) errores.push('meta: «fechas» vacío');
  if (meta.empresas !== empresas.length) errores.push(`meta: dice ${meta.empresas} empresas y empresas.json trae ${empresas.length}`);
  for (const e of empresas) revisar(e as unknown as Record<string, unknown>, ESQUEMA_EMPRESA, `empresa ${e.simbolo}`, errores);
  if (mercado.indice.length !== meta.fechas.length) errores.push('mercado: «indice» no tiene una entrada por fecha');
  if (mercado.caida.length !== meta.fechas.length) errores.push('mercado: «caida» no tiene una entrada por fecha');
  if (!mercado.referencia?.nombre) errores.push('mercado: falta «referencia.nombre»');
  informar(errores);
}

export function validarFicha(f: Ficha, fechas: string[]): void {
  const errores: string[] = [];
  if (f.precio.cierre.length !== fechas.length || f.precio.ajustado.length !== fechas.length) {
    errores.push(`ficha ${f.simbolo}: las series de precio no coinciden con las ${fechas.length} fechas`);
  }
  f.trimestres.forEach((t, i) => revisar(t as unknown as Record<string, unknown>, ESQUEMA_TRIMESTRE, `ficha ${f.simbolo}, trimestre ${i}`, errores));
  for (const p of f.perfil) {
    if (typeof p.percentil !== 'number' || (p.eje !== 'Calidad' && p.eje !== 'Valor')) errores.push(`ficha ${f.simbolo}: perfil inválido ${JSON.stringify(p)}`);
  }
  informar(errores);
}

export function validarCarteras(idx: CarterasIndice): void {
  const errores: string[] = [];
  const slugs = new Set<string>();
  for (const g of idx.gestores) {
    if (slugs.has(g.slug)) errores.push(`carteras: slug repetido «${g.slug}»`);
    slugs.add(g.slug);
    if (!g.slug || !g.nombre || typeof g.vigente !== 'boolean') errores.push(`carteras: gestor incompleto ${JSON.stringify(g.id)}`);
  }
  for (const r of idx.repetidas) {
    if (r.n_gestores !== r.gestores.length) errores.push(`carteras: «${r.emisor}» dice ${r.n_gestores} gestores y lista ${r.gestores.length}`);
    for (const g of r.gestores) if (!slugs.has(g.slug)) errores.push(`carteras: «${r.emisor}» cita al gestor desconocido «${g.slug}»`);
  }
  for (const [ticker, gs] of Object.entries(idx.por_ticker)) {
    for (const g of gs) if (!slugs.has(g.slug)) errores.push(`carteras: ${ticker} cita al gestor desconocido «${g.slug}»`);
  }
  informar(errores);
}

export function validarCartera(c: Cartera): void {
  const errores: string[] = [];
  if (c.periodos.length === 0) errores.push(`cartera ${c.slug}: sin períodos`);
  for (const p of c.periodos) {
    const suma = p.posiciones.reduce((s, x) => s + (x.peso ?? 0), 0);
    if (p.posiciones.length > 0 && Math.abs(suma - 1) > 0.001) errores.push(`cartera ${c.slug} ${p.periodo}: los pesos suman ${suma.toFixed(4)}`);
    if (p.posiciones.length !== p.n_posiciones) errores.push(`cartera ${c.slug} ${p.periodo}: n_posiciones no coincide con la lista`);
  }
  informar(errores);
}

function informar(errores: string[]): void {
  if (errores.length === 0) return;
  const lista = errores.slice(0, 10).map((e) => `  - ${e}`).join('\n');
  const mas = errores.length > 10 ? `\n  … y ${errores.length - 10} más` : '';
  throw new Error(`Los datos del backend no cumplen el contrato esperado por el frontend:\n${lista}${mas}`);
}
