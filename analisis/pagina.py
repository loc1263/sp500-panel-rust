# Presentación compartida: estilo de las páginas HTML, tablas y formatos de números.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import html
import math
from pathlib import Path

import plotly.graph_objects as go
import plotly.offline
from plotly.colors import qualitative

ARCHIVO_PLOTLY = "plotly.min.js"
PALETA = qualitative.Safe


def color_sector(sector: str, sectores: list[str]) -> str:
    ordenados = sorted(set(sectores))
    return PALETA[ordenados.index(sector) % len(PALETA)] if sector in ordenados else "#888888"


# ---- formatos: devuelven texto; un dato ausente se muestra como un guion.
def _ausente(x) -> bool:
    return x is None or (isinstance(x, float) and math.isnan(x))


def pct(x, dec=1) -> str:
    return "–" if _ausente(x) else f"{x * 100:.{dec}f}%"


def num(x, dec=2) -> str:
    return "–" if _ausente(x) else f"{x:,.{dec}f}"


def mult(x, dec=1) -> str:
    return "–" if _ausente(x) else f"{x:.{dec}f}x"


def usd(x) -> str:
    if _ausente(x):
        return "–"
    for limite, sufijo in [(1e12, "T"), (1e9, "B"), (1e6, "M")]:
        if abs(x) >= limite:
            return f"${x / limite:,.1f}{sufijo}"
    return f"${x:,.0f}"


def puntos(x) -> str:
    return "–" if _ausente(x) else f"{x:.0f}"


def texto(x) -> str:
    return "–" if _ausente(x) or x == "" else str(x)


# ---- tablas
def tabla(df, columnas) -> str:
    """columnas: lista de (título, columna, formato, clases); la primera clase es la alineación ('l' o 'r')."""
    cab = "".join(f'<th class="{a.split()[0]}">{html.escape(t)}</th>' for t, _, _, a in columnas)
    filas = []
    for _, r in df.iterrows():
        celdas = "".join(
            f'<td class="{a}" title="{html.escape(f(r[c]))}">{html.escape(f(r[c]))}</td>' for _, c, f, a in columnas
        )
        filas.append(f"<tr>{celdas}</tr>")
    return f'<div class="tabla"><table><thead><tr>{cab}</tr></thead><tbody>{"".join(filas)}</tbody></table></div>'


def tarjetas(items) -> str:
    """items: lista de (etiqueta, valor, nota)."""
    c = "".join(
        f'<div class="tarjeta"><div class="et">{html.escape(e)}</div><div class="val">{html.escape(v)}</div>'
        f'<div class="nota">{html.escape(n)}</div></div>'
        for e, v, n in items
    )
    return f'<div class="tarjetas">{c}</div>'


def grafico(fig: go.Figure, alto=420) -> str:
    fig.update_layout(
        template="plotly_white",
        height=alto,
        margin=dict(l=50, r=20, t=40, b=40),
        font=dict(family="Segoe UI, system-ui, sans-serif", size=12),
        legend=dict(orientation="h", y=-0.2),
    )
    return fig.to_html(full_html=False, include_plotlyjs=False, config={"displaylogo": False})


def seccion(titulo: str, contenido: str, nota: str = "") -> str:
    n = f'<p class="nota-seccion">{nota}</p>' if nota else ""
    return f"<section><h2>{html.escape(titulo)}</h2>{n}{contenido}</section>"


CSS = """
:root{--fg:#1f2933;--sub:#5f6c7b;--borde:#dde3ea;--fondo:#f5f7fa;--acento:#1f6feb}
*{box-sizing:border-box}
body{margin:0;background:var(--fondo);color:var(--fg);font:14px/1.5 "Segoe UI",system-ui,sans-serif}
main{max-width:1400px;margin:0 auto;padding:24px 16px 48px}
header h1{margin:0 0 4px;font-size:26px}
header .sub{color:var(--sub);margin:0 0 20px}
section{background:#fff;border:1px solid var(--borde);border-radius:8px;padding:16px 20px;margin:16px 0}
section h2{margin:0 0 8px;font-size:17px}
.nota-seccion{color:var(--sub);margin:0 0 12px}
.tabla{overflow-x:auto}
table{border-collapse:collapse;width:100%;font-size:13px;font-variant-numeric:tabular-nums}
td,th{white-space:nowrap}
.nm{max-width:190px;overflow:hidden;text-overflow:ellipsis}
th{background:#eef2f6;font-weight:600;white-space:nowrap}
th,td{padding:6px 10px;border-bottom:1px solid var(--borde)}
.l{text-align:left}.r{text-align:right}
tbody tr:hover{background:#f7f9fc}
.tarjetas{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:12px;margin:8px 0}
.tarjeta{border:1px solid var(--borde);border-radius:8px;padding:10px 12px}
.tarjeta .et{color:var(--sub);font-size:12px}
.tarjeta .val{font-size:20px;font-weight:600}
.tarjeta .nota{color:var(--sub);font-size:12px}
.aviso{background:#fff8e1;border:1px solid #f0d98a;border-radius:8px;padding:10px 14px;margin:12px 0}
.pie{color:var(--sub);font-size:12px;margin-top:24px}
@media print{body{background:#fff}section{break-inside:avoid;border-color:#ccc}}
"""


def pagina(titulo: str, subtitulo: str, bloques: list[str], pie: str = "") -> str:
    return (
        '<!doctype html><html lang="es"><head><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width,initial-scale=1">'
        f"<title>{html.escape(titulo)}</title><style>{CSS}</style>"
        f'<script src="{ARCHIVO_PLOTLY}"></script></head><body><main>'
        f'<header><h1>{html.escape(titulo)}</h1><p class="sub">{html.escape(subtitulo)}</p></header>'
        f'{"".join(bloques)}<p class="pie">{html.escape(pie)}</p></main></body></html>'
    )


def escribir(carpeta: Path, nombre: str, contenido: str) -> Path:
    carpeta.mkdir(parents=True, exist_ok=True)
    js = carpeta / ARCHIVO_PLOTLY
    if not js.exists():
        js.write_text(plotly.offline.get_plotlyjs(), encoding="utf-8")
    ruta = carpeta / nombre
    ruta.write_text(contenido, encoding="utf-8")
    return ruta
