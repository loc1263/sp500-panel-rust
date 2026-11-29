# Ficha completa de una empresa: valoración, calidad, precio, riesgo, fundamentales y comparables.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import numpy as np
import pandas as pd
import plotly.graph_objects as go
from plotly.subplots import make_subplots

from . import pagina as pg
from . import riesgo
from .datos import Datos

AVISOS_ACCIONES = {
    "sin_acciones": "No hay dato de acciones en circulación (típico de empresas con varias clases de acciones): "
    "no se calcula capitalización ni múltiplos.",
    "inconsistente": "Las acciones de la portada del informe no coinciden con las del balance: "
    "no se calcula capitalización ni múltiplos.",
    "sin_verificar": "Las acciones en circulación no se pudieron cotejar con el balance; los múltiplos son orientativos.",
}


def _mediana(df: pd.DataFrame, sector: str, col: str):
    return df.loc[df["Sector"] == sector, col].median()


def _tarjeta(df, fila, etiqueta, col, formato):
    med = _mediana(df, fila["Sector"], col)
    nota = f"sector: {formato(med)}" if pd.notna(med) else "sector: –"
    return (etiqueta, formato(fila[col]), nota)


def figura_precio(datos: Datos, simbolo: str, sesiones_media: int) -> go.Figure:
    cierre = datos.cierre[simbolo].dropna()
    ajustado = datos.ajustado[simbolo].dropna()
    fig = make_subplots(rows=2, cols=1, shared_xaxes=True, row_heights=[0.72, 0.28], vertical_spacing=0.05)
    fig.add_trace(go.Scatter(x=cierre.index, y=cierre, name="Cierre", line=dict(color="#1f6feb")), row=1, col=1)
    media = cierre.rolling(sesiones_media).mean()
    fig.add_trace(go.Scatter(x=media.index, y=media, name=f"Media {sesiones_media} sesiones", line=dict(color="#f29d38", width=1.5)), row=1, col=1)
    caida = riesgo.curva_caida(ajustado)
    fig.add_trace(go.Scatter(x=caida.index, y=caida, name="Caída desde el máximo", fill="tozeroy", line=dict(color="#d1495b", width=1)), row=2, col=1)
    fig.update_yaxes(title="Precio (USD)", row=1, col=1)
    fig.update_yaxes(title="Caída", tickformat=".0%", row=2, col=1)
    return fig


def figura_resultados(ind: pd.DataFrame) -> go.Figure:
    d = ind.dropna(subset=["Revenue_Q"], how="all")
    fig = go.Figure()
    fig.add_trace(go.Bar(x=d["PeriodEnd"], y=d["Revenue_Q"], name="Ingresos del trimestre", marker_color="#9db8e8"))
    fig.add_trace(go.Bar(x=d["PeriodEnd"], y=d["NetIncome_Q"], name="Utilidad neta del trimestre", marker_color="#1f6feb"))
    fig.update_layout(barmode="group")
    fig.update_yaxes(title="USD")
    return fig


def figura_margenes(ind: pd.DataFrame) -> go.Figure:
    fig = go.Figure()
    for col, nombre in [("GrossMargin", "Bruto"), ("OperatingMargin", "Operativo"), ("NetMargin", "Neto"), ("FCFMargin", "FCF")]:
        if ind[col].notna().any():
            fig.add_trace(go.Scatter(x=ind["PeriodEnd"], y=ind[col], name=nombre, mode="lines+markers"))
    fig.update_yaxes(title="Margen (12 meses)", tickformat=".0%")
    return fig


def figura_flujo(ind: pd.DataFrame) -> go.Figure:
    fig = go.Figure()
    fig.add_trace(go.Scatter(x=ind["PeriodEnd"], y=ind["NetIncome_TTM"], name="Utilidad neta (12 m)", mode="lines+markers"))
    fig.add_trace(go.Scatter(x=ind["PeriodEnd"], y=ind["FCF_TTM"], name="Flujo de caja libre (12 m)", mode="lines+markers"))
    fig.add_trace(go.Scatter(x=ind["PeriodEnd"], y=ind["EBITDA_TTM"], name="EBITDA (12 m)", mode="lines+markers"))
    fig.update_yaxes(title="USD")
    return fig


def figura_solidez(ind: pd.DataFrame) -> go.Figure:
    fig = go.Figure()
    fig.add_trace(go.Scatter(x=ind["PeriodEnd"], y=ind["NetDebtToEBITDA"], name="Deuda neta / EBITDA", mode="lines+markers"))
    fig.add_trace(go.Scatter(x=ind["PeriodEnd"], y=ind["CurrentRatio"], name="Razón corriente", mode="lines+markers"))
    fig.add_trace(go.Scatter(x=ind["PeriodEnd"], y=ind["InterestCoverage"].clip(upper=50), name="Cobertura de intereses (tope 50x)", mode="lines+markers"))
    fig.update_yaxes(title="Veces")
    return fig


def figura_perfil(fila: pd.Series, df: pd.DataFrame, cfg: dict) -> go.Figure:
    """Percentil de cada métrica frente a su sector (50 = mediana del sector)."""
    nombres, valores, colores = [], [], []
    for eje, grupos, color in [("Calidad", cfg["calidad"], "#1f6feb"), ("Valor", cfg["valor"], "#2a9d8f")]:
        for g in grupos:
            for m in g["metricas"]:
                v = fila.get(f"pct_{m['columna']}")
                if pd.notna(v):
                    nombres.append(f"{eje} · {m['columna']}")
                    valores.append(v)
                    colores.append(color)
    fig = go.Figure(go.Bar(x=valores, y=nombres, orientation="h", marker_color=colores, text=[f"{v:.0f}" for v in valores], textposition="outside"))
    fig.add_vline(x=50, line_dash="dot", line_color="#888")
    fig.update_xaxes(title="Percentil dentro del sector (100 = mejor)", range=[0, 110])
    fig.update_yaxes(autorange="reversed")
    return fig


def comparables(df: pd.DataFrame, fila: pd.Series, cantidad: int = 10) -> pd.DataFrame:
    mismos = df[(df["SubIndustry"] == fila["SubIndustry"]) & (df["Sector"] == fila["Sector"])]
    if len(mismos) < 6:
        mismos = df[df["Sector"] == fila["Sector"]]
    top = mismos.sort_values("MarketCap", ascending=False, na_position="last").head(cantidad)
    if fila["Symbol"] not in set(top["Symbol"]):
        top = pd.concat([top.head(cantidad - 1), mismos[mismos["Symbol"] == fila["Symbol"]]])
    return top


COLUMNAS_COMPARABLES = [
    ("Símbolo", "Symbol", pg.texto, "l"),
    ("Empresa", "Name", pg.texto, "l nm"),
    ("Cap.", "MarketCap", pg.usd, "r"),
    ("P/E", "PE", pg.mult, "r"),
    ("EV/EBITDA", "EV_EBITDA", pg.mult, "r"),
    ("FCF yield", "FCFYield", pg.pct, "r"),
    ("ROE", "ROE", pg.pct, "r"),
    ("Marg. op.", "OperatingMargin", pg.pct, "r"),
    ("Crec. ingresos", "Crec_Ingresos_TTM", pg.pct, "r"),
    ("Calidad", "Calidad", pg.puntos, "r"),
    ("Valor", "Valor", pg.puntos, "r"),
    ("Puntaje", "Puntaje", pg.puntos, "r"),
]


def generar(simbolo: str, datos: Datos, df: pd.DataFrame, est: pd.DataFrame, cfg: dict, fecha: str) -> str:
    sel = df[df["Symbol"] == simbolo]
    if sel.empty:
        raise ValueError(f"{simbolo}: sin datos de valoración (¿omitido del pipeline?)")
    f = sel.iloc[0]
    e = est[est["Symbol"] == simbolo].iloc[0]
    ind = datos.indicadores[datos.indicadores["Symbol"] == simbolo].sort_values("PeriodEnd")
    rk = cfg["riesgo"]

    bloques = []
    aviso = AVISOS_ACCIONES.get(f["SharesCheck"])
    if aviso:
        bloques.append(f'<div class="aviso"><b>Datos a tener en cuenta.</b> {aviso}</div>')
    if f["Alertas"]:
        bloques.append(f'<div class="aviso"><b>Revisar.</b> {f["Alertas"]}.</div>')

    rank = f"#{int(f['RankSector'])} de {int(f['EmpresasSector'])}" if pd.notna(f["RankSector"]) else "sin puntaje"
    bloques.append(
        pg.seccion(
            "Resumen",
            pg.tarjetas(
                [
                    ("Precio", pg.num(f["Price"]), f"al {f['PriceDate']:%Y-%m-%d}"),
                    ("Capitalización", pg.usd(f["MarketCap"]), f"acciones: {f['SharesCheck']}"),
                    ("Puntaje", pg.puntos(f["Puntaje"]), f"{rank} en su sector"),
                    ("Calidad", pg.puntos(f["Calidad"]), "0–100 frente al sector"),
                    ("Valor", pg.puntos(f["Valor"]), "0–100 frente al sector"),
                    ("Último período", f"{f['UltimoPeriodo']:%Y-%m-%d}", "fundamentales"),
                ]
            ),
        )
    )
    bloques.append(
        pg.seccion(
            "Valoración",
            pg.tarjetas(
                [
                    _tarjeta(df, f, "P/E", "PE", pg.mult),
                    _tarjeta(df, f, "EV/EBITDA", "EV_EBITDA", pg.mult),
                    _tarjeta(df, f, "P/S", "PS", pg.mult),
                    _tarjeta(df, f, "P/B", "PB", pg.mult),
                    _tarjeta(df, f, "FCF yield", "FCFYield", pg.pct),
                    _tarjeta(df, f, "Rend. al accionista", "RendimientoAccionista", pg.pct),
                ]
            ),
            "Debajo de cada valor, la mediana del sector. El rendimiento al accionista suma dividendos y recompras.",
        )
    )
    bloques.append(
        pg.seccion(
            "Calidad del negocio",
            pg.tarjetas(
                [
                    _tarjeta(df, f, "ROE", "ROE", pg.pct),
                    _tarjeta(df, f, "ROA", "ROA", pg.pct),
                    _tarjeta(df, f, "Margen operativo", "OperatingMargin", pg.pct),
                    _tarjeta(df, f, "Margen FCF", "FCFMargin", pg.pct),
                    _tarjeta(df, f, "Deuda neta / EBITDA", "NetDebtToEBITDA", pg.mult),
                    _tarjeta(df, f, "Cobertura de intereses", "InterestCoverage", pg.mult),
                    _tarjeta(df, f, "Crec. ingresos (12 m)", "Crec_Ingresos_TTM", pg.pct),
                    _tarjeta(df, f, "Crec. utilidad op. (12 m)", "Crec_UtilidadOp_TTM", pg.pct),
                ]
            ),
        )
    )
    bloques.append(pg.seccion("Perfil frente al sector", pg.grafico(figura_perfil(f, df, cfg), 120 + 26 * 12)))
    bloques.append(pg.seccion("Precio y caídas (5 años)", pg.grafico(figura_precio(datos, simbolo, 200), 520)))

    def med(col):
        return est.loc[est["Sector"] == f["Sector"], col].median()

    riesgo_tarjetas = [
        ("Retorno 1 año", pg.pct(e["Retorno_1A"]), f"sector: {pg.pct(med('Retorno_1A'))}"),
        ("Retorno 3 años", pg.pct(e["Retorno_3A"]), f"sector: {pg.pct(med('Retorno_3A'))}"),
        ("CAGR", pg.pct(e["CAGR"]), f"sector: {pg.pct(med('CAGR'))}"),
        ("Volatilidad anual", pg.pct(e["Vol"]), f"sector: {pg.pct(med('Vol'))}"),
        ("Sharpe", pg.num(e["Sharpe"]), f"sector: {pg.num(med('Sharpe'))}"),
        ("Caída máxima", pg.pct(e["MaxDD"]), f"sector: {pg.pct(med('MaxDD'))}"),
        ("Beta", pg.num(e["Beta"]), f"sector: {pg.num(med('Beta'))}"),
        ("Corr. con el mercado", pg.num(e["Corr_Mercado"]), "referencia equiponderada"),
    ]
    bloques.append(
        pg.seccion(
            "Riesgo y retorno",
            pg.tarjetas(riesgo_tarjetas),
            f"Precio ajustado por dividendos y splits; tasa libre de riesgo {rk['tasa_libre_riesgo']:.1%}. "
            "Sin sesiones suficientes (menos de un año) las métricas anuales no se calculan.",
        )
    )
    if len(ind):
        bloques.append(pg.seccion("Ingresos y utilidad por trimestre", pg.grafico(figura_resultados(ind), 380)))
        bloques.append(pg.seccion("Márgenes (últimos 12 meses)", pg.grafico(figura_margenes(ind), 380)))
        bloques.append(pg.seccion("Utilidad, EBITDA y flujo de caja libre (últimos 12 meses)", pg.grafico(figura_flujo(ind), 380)))
        bloques.append(pg.seccion("Solidez financiera", pg.grafico(figura_solidez(ind), 380), "Deuda neta considera solo la deuda de largo plazo no corriente."))
    comp = comparables(df, f)
    bloques.append(
        pg.seccion(
            f"Comparables · {f['SubIndustry']}",
            pg.tabla(comp, COLUMNAS_COMPARABLES),
            "Misma subindustria (o sector si hay pocas empresas), ordenadas por capitalización.",
        )
    )
    return pg.pagina(
        f"{simbolo} · {f['Name']}",
        f"{f['Sector']} · {f['SubIndustry']} · datos al {fecha}",
        bloques,
        "Generado a partir de los CSV del pipeline. No es una recomendación de inversión.",
    )
