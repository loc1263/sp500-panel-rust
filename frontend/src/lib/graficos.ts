// Especificaciones de los gráficos (datos y diseño de Plotly), construidas a partir de los datos del backend.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

import { METRICAS } from './etiquetas';
import type { Cartera, Empresa, Ficha, Mercado, PeriodoCartera, Trimestre } from './tipos';

export interface Spec {
  data: Record<string, unknown>[];
  layout: Record<string, unknown>;
}

const PALETA = ['#88CCEE', '#CC6677', '#DDCC77', '#117733', '#332288', '#AA4499', '#44AA99', '#999933', '#882255', '#661100', '#888888'];
const AZUL = '#1f6feb';
const ROJO = '#d1495b';
const NARANJA = '#f29d38';
const VERDE = '#2a9d8f';

export function colorSector(sector: string, sectores: string[]): string {
  const i = [...sectores].sort().indexOf(sector);
  return i < 0 ? '#888888' : PALETA[i % PALETA.length];
}

// Cuantil con interpolación lineal (igual que numpy/pandas).
export function cuantil(valores: number[], q: number): number {
  const v = [...valores].sort((a, b) => a - b);
  const pos = (v.length - 1) * q;
  const i = Math.floor(pos);
  return i + 1 < v.length ? v[i] + (v[i + 1] - v[i]) * (pos - i) : v[i];
}

const linea = (x0: number, x1: number, y0: number, y1: number) => ({
  type: 'line', xref: 'x', yref: 'y', x0, x1, y0, y1, line: { dash: 'dot', color: '#aaaaaa' },
});

export function dispersionCalidadValor(emps: Empresa[], sectores: string[]): Spec {
  const con = emps.filter((e) => e.calidad !== null && e.valor !== null);
  return {
    data: sectores.map((sec) => {
      const d = con.filter((e) => e.sector === sec);
      return {
        type: 'scatter', mode: 'markers', name: sec,
        x: d.map((e) => e.valor), y: d.map((e) => e.calidad),
        text: d.map((e) => `${e.simbolo} · ${e.nombre}`),
        hovertemplate: '%{text}<br>Valor %{x:.0f} · Calidad %{y:.0f}<extra></extra>',
        marker: { color: colorSector(sec, sectores), size: 7, opacity: 0.8 },
      };
    }),
    layout: {
      xaxis: { title: { text: 'Valor (más alto = más barata dentro de su sector)' }, range: [0, 100] },
      yaxis: { title: { text: 'Calidad (más alto = mejor negocio dentro de su sector)' }, range: [0, 100] },
      shapes: [linea(50, 50, 0, 100), linea(0, 100, 50, 50)],
    },
  };
}

export function dispersionRiesgo(emps: Empresa[], sectores: string[]): Spec {
  const con = emps.filter((e) => e.cagr !== null && e.vol !== null);
  // Los ejes se acotan a los percentiles 1-99 para que unos pocos casos extremos no aplasten el resto.
  const cagr = con.map((e) => e.cagr as number);
  const vol = con.map((e) => e.vol as number);
  const yMin = cuantil(cagr, 0.01) * 1.15, yMax = cuantil(cagr, 0.99) * 1.15;
  const xMin = cuantil(vol, 0.01) * 0.9, xMax = cuantil(vol, 0.99) * 1.1;
  const fuera = con.filter((e) => (e.cagr as number) > yMax || (e.cagr as number) < yMin || (e.vol as number) > xMax || (e.vol as number) < xMin);
  const pc = (x: number) => `${(x * 100).toFixed(0)}%`;
  return {
    data: sectores.map((sec) => {
      const d = con.filter((e) => e.sector === sec);
      return {
        type: 'scatter', mode: 'markers', name: sec,
        x: d.map((e) => e.vol), y: d.map((e) => e.cagr),
        text: d.map((e) => `${e.simbolo} · ${e.nombre}`),
        customdata: d.map((e) => [e.sharpe, e.max_dd]),
        hovertemplate: '%{text}<br>Retorno anual %{y:.1%} · Volatilidad %{x:.1%}<br>Sharpe %{customdata[0]:.2f} · Caída máx. %{customdata[1]:.0%}<extra></extra>',
        marker: { color: colorSector(sec, sectores), size: 7, opacity: 0.8 },
      };
    }),
    layout: {
      xaxis: { title: { text: 'Volatilidad anual' }, tickformat: '.0%', range: [xMin, xMax] },
      yaxis: { title: { text: 'Retorno anualizado (CAGR)' }, tickformat: '.0%', range: [yMin, yMax] },
      annotations: fuera.length
        ? [{
            text: `Fuera de escala: ${fuera.map((e) => `${e.simbolo} (${pc(e.cagr as number)}; vol. ${pc(e.vol as number)})`).join(', ')}`,
            xref: 'paper', yref: 'paper', x: 0, y: 1.1, showarrow: false, font: { size: 11, color: '#5f6c7b' },
          }]
        : [],
    },
  };
}

// Dos paneles con el eje de tiempo compartido: arriba el valor, abajo la caída desde el máximo.
function apilado(tituloArriba: string): Record<string, unknown> {
  return {
    xaxis: { domain: [0, 1], anchor: 'y', showticklabels: false },
    xaxis2: { domain: [0, 1], anchor: 'y2', matches: 'x' },
    yaxis: { domain: [0.34, 1], anchor: 'x', title: { text: tituloArriba } },
    yaxis2: { domain: [0, 0.26], anchor: 'x2', title: { text: 'Caída' }, tickformat: '.0%' },
  };
}

const caidaDesdeMaximo = (v: number[]) => {
  let max = -Infinity;
  return v.map((x) => ((max = Math.max(max, x)), x / max - 1));
};

export function mercadoIndice(m: Mercado, fechas: string[]): Spec {
  const x: string[] = [], indice: number[] = [];
  fechas.forEach((d, i) => {
    const v = m.indice[i];
    if (v !== null) {
      x.push(d);
      indice.push(v);
    }
  });
  return {
    data: [
      { type: 'scatter', mode: 'lines', name: `${m.referencia.nombre} (base 100)`, x, y: indice, xaxis: 'x', yaxis: 'y', line: { color: AZUL } },
      { type: 'scatter', mode: 'lines', name: 'Caída desde el máximo', x, y: caidaDesdeMaximo(indice), xaxis: 'x2', yaxis: 'y2', fill: 'tozeroy', line: { color: ROJO, width: 1 } },
    ],
    layout: apilado('Índice'),
  };
}

export function correlacionSectores(m: Mercado): Spec {
  const c = m.correlacion;
  return {
    data: [{
      type: 'heatmap', z: c.matriz, x: c.sectores, y: c.sectores, zmin: 0, zmax: 1, colorscale: 'Blues',
      text: c.matriz.map((f) => f.map((v) => (v === null ? '' : v.toFixed(2)))), texttemplate: '%{text}',
      hovertemplate: '%{y} / %{x}: %{z:.2f}<extra></extra>',
    }],
    layout: { yaxis: { autorange: 'reversed' }, margin: { l: 170, b: 130, t: 20, r: 20 } },
  };
}

export function precioCaida(f: Ficha, fechas: string[], sesionesMedia: number): Spec {
  const x: string[] = [], cierre: number[] = [];
  const xa: string[] = [], ajustado: number[] = [];
  fechas.forEach((d, i) => {
    const c = f.precio.cierre[i], a = f.precio.ajustado[i];
    if (c !== null) { x.push(d); cierre.push(c); }
    if (a !== null) { xa.push(d); ajustado.push(a); }
  });
  let suma = 0;
  const media = cierre.map((v, i) => {
    suma += v;
    if (i >= sesionesMedia) suma -= cierre[i - sesionesMedia];
    return i >= sesionesMedia - 1 ? suma / sesionesMedia : null;
  });
  return {
    data: [
      { type: 'scatter', mode: 'lines', name: 'Cierre', x, y: cierre, xaxis: 'x', yaxis: 'y', line: { color: AZUL } },
      { type: 'scatter', mode: 'lines', name: `Media ${sesionesMedia} sesiones`, x, y: media, xaxis: 'x', yaxis: 'y', line: { color: NARANJA, width: 1.5 } },
      { type: 'scatter', mode: 'lines', name: 'Caída desde el máximo', x: xa, y: caidaDesdeMaximo(ajustado), xaxis: 'x2', yaxis: 'y2', fill: 'tozeroy', line: { color: ROJO, width: 1 } },
    ],
    layout: apilado('Precio (USD)'),
  };
}

export function perfilSector(f: Ficha): Spec {
  const items = f.perfil;
  return {
    data: [{
      type: 'bar', orientation: 'h',
      x: items.map((i) => i.percentil),
      y: items.map((i) => `${i.eje} · ${METRICAS[i.metrica] ?? i.metrica}`),
      marker: { color: items.map((i) => (i.eje === 'Calidad' ? AZUL : VERDE)) },
      text: items.map((i) => i.percentil.toFixed(0)), textposition: 'outside', cliponaxis: false,
      hovertemplate: '%{y}: percentil %{x:.0f}<extra></extra>',
    }],
    layout: {
      xaxis: { title: { text: 'Percentil dentro del sector (100 = mejor)' }, range: [0, 110] },
      yaxis: { autorange: 'reversed' },
      margin: { l: 10, r: 30, t: 20, b: 50 }, // el margen izquierdo se ajusta solo a la longitud de las etiquetas
      shapes: [{ type: 'line', xref: 'x', yref: 'paper', x0: 50, x1: 50, y0: 0, y1: 1, line: { dash: 'dot', color: '#888888' } }],
    },
  };
}

type Clave = keyof Trimestre;
const serie = (t: Trimestre[], clave: Clave) => t.map((r) => r[clave] as number | null);
const tieneDatos = (t: Trimestre[], clave: Clave) => serie(t, clave).some((v) => v !== null);

function lineas(t: Trimestre[], series: [Clave, string][], eje: Record<string, unknown>, tope?: number): Spec {
  return {
    data: series
      .filter(([c]) => tieneDatos(t, c))
      .map(([c, nombre]) => ({
        type: 'scatter', mode: 'lines+markers', name: nombre, x: t.map((r) => r.fin),
        y: serie(t, c).map((v) => (v !== null && tope !== undefined && c === 'cobertura_intereses' ? Math.min(v, tope) : v)),
      })),
    layout: { yaxis: eje },
  };
}

export function resultadosTrimestre(t: Trimestre[]): Spec {
  const x = t.map((r) => r.fin);
  return {
    data: [
      { type: 'bar', name: 'Ingresos del trimestre', x, y: serie(t, 'ingresos_q'), marker: { color: '#9db8e8' } },
      { type: 'bar', name: 'Utilidad neta del trimestre', x, y: serie(t, 'utilidad_neta_q'), marker: { color: AZUL } },
    ],
    layout: { barmode: 'group', yaxis: { title: { text: 'USD' } } },
  };
}

export const margenes = (t: Trimestre[]) =>
  lineas(t, [['margen_bruto', 'Bruto'], ['margen_operativo', 'Operativo'], ['margen_neto', 'Neto'], ['margen_fcf', 'FCF']],
    { title: { text: 'Margen (12 meses)' }, tickformat: '.0%' });

export const flujo = (t: Trimestre[]) =>
  lineas(t, [['utilidad_neta_ttm', 'Utilidad neta (12 m)'], ['fcf_ttm', 'Flujo de caja libre (12 m)'], ['ebitda_ttm', 'EBITDA (12 m)']],
    { title: { text: 'USD' } });

export const solidez = (t: Trimestre[]) =>
  lineas(t, [['deuda_neta_ebitda', 'Deuda neta / EBITDA'], ['razon_corriente', 'Razón corriente'], ['cobertura_intereses', 'Cobertura de intereses (tope 50x)']],
    { title: { text: 'Veces' } }, 50);

// ---- Carteras de gestores (13F)
const COLOR_ESTADO: Record<string, string> = { nueva: '#1a56c4', aumentada: '#2a9d8f', reducida: '#d1495b', igual: '#9db8e8' };

export function topPosiciones(p: PeriodoCartera, n = 15): Spec {
  const top = p.posiciones.slice(0, n);
  return {
    data: [{
      type: 'bar', orientation: 'h',
      x: top.map((x) => (x.peso ?? 0) * 100),
      y: top.map((x) => x.ticker ?? (x.emisor.length > 28 ? `${x.emisor.slice(0, 27)}…` : x.emisor)),
      marker: { color: top.map((x) => COLOR_ESTADO[x.estado ?? 'igual']) },
      text: top.map((x) => `${((x.peso ?? 0) * 100).toFixed(1)}%`), textposition: 'outside', cliponaxis: false,
      customdata: top.map((x) => [x.emisor, x.estado ?? 'sin dato']),
      hovertemplate: '%{customdata[0]}<br>Peso %{x:.2f}% · %{customdata[1]}<extra></extra>',
    }],
    layout: {
      xaxis: { title: { text: 'Peso en la cartera reportada (%)' }, rangemode: 'tozero' },
      yaxis: { autorange: 'reversed' },
      margin: { l: 10, r: 40, t: 20, b: 50 },
    },
  };
}

export function evolucionPesos(c: Cartera, n = 8): Spec {
  const ultimo = c.periodos[c.periodos.length - 1];
  const clave = (x: { ticker: string | null; emisor: string }) => x.ticker ?? x.emisor;
  const mayores = ultimo.posiciones.slice(0, n);
  return {
    data: mayores.map((m) => ({
      type: 'scatter', mode: 'lines+markers', name: m.ticker ?? m.emisor,
      x: c.periodos.map((p) => p.periodo),
      y: c.periodos.map((p) => (p.posiciones.find((x) => clave(x) === clave(m))?.peso ?? 0) * 100),
      hovertemplate: `${m.emisor}<br>%{x}: %{y:.1f}%<extra></extra>`,
    })),
    layout: { yaxis: { title: { text: 'Peso (%)' }, rangemode: 'tozero' }, xaxis: { type: 'category' } },
  };
}

export function historialCartera(c: Cartera): Spec {
  const x = c.periodos.map((p) => p.periodo);
  return {
    data: [
      { type: 'bar', name: 'Valor reportado (US$ mil millones)', x, y: c.periodos.map((p) => (p.valor_total ?? 0) / 1e9), marker: { color: '#9db8e8' }, yaxis: 'y' },
      { type: 'scatter', mode: 'lines+markers', name: 'Posiciones', x, y: c.periodos.map((p) => p.n_posiciones), yaxis: 'y2', line: { color: '#f29d38' } },
    ],
    layout: {
      xaxis: { type: 'category' },
      yaxis: { title: { text: 'US$ mil millones' } },
      yaxis2: { title: { text: 'Posiciones' }, overlaying: 'y', side: 'right', rangemode: 'tozero' },
    },
  };
}
