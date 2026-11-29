// Formatos de números y textos para las tablas y tarjetas.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

type V = number | null | undefined;
const AUSENTE = '–';

const entero = (x: number, dec: number) =>
  x.toLocaleString('en-US', { minimumFractionDigits: dec, maximumFractionDigits: dec });

export const pct = (x: V, dec = 1) => (x == null ? AUSENTE : `${entero(x * 100, dec)}%`);
export const num = (x: V, dec = 2) => (x == null ? AUSENTE : entero(x, dec));
export const mult = (x: V, dec = 1) => (x == null ? AUSENTE : `${entero(x, dec)}x`);
export const puntos = (x: V) => (x == null ? AUSENTE : entero(x, 0));

export function usd(x: V): string {
  if (x == null) return AUSENTE;
  for (const [limite, sufijo] of [[1e12, 'T'], [1e9, 'B'], [1e6, 'M']] as const) {
    if (Math.abs(x) >= limite) return `$${entero(x / limite, 1)}${sufijo}`;
  }
  return `$${entero(x, 0)}`;
}

export const texto = (x: string | null | undefined) => (x == null || x === '' ? AUSENTE : x);

// "2026-11-29T14:04:50Z" -> "2026-11-29 14:04 UTC"
export const fechaHora = (iso: string) => iso.replace('T', ' ').replace(/:\d\dZ$/, ' UTC');
