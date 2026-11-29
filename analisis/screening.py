# Screening por calidad y valor: puntajes por percentil dentro del sector.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import numpy as np
import pandas as pd
import plotly.graph_objects as go

from . import pagina as pg
from .datos import Datos, ultimo_periodo


def percentil(valores: pd.Series, sectores: pd.Series, min_sector: int) -> pd.Series:
    """Percentil (0-100) de cada valor entre los de su sector; mayor = mejor.

    Con menos de `min_sector` datos válidos en el sector se compara contra todo el universo.
    """
    n_sector = valores.groupby(sectores).transform("count")
    rango_sector = valores.groupby(sectores).rank(method="average")
    p_sector = (rango_sector - 0.5) / n_sector
    p_universo = (valores.rank(method="average") - 0.5) / valores.count()
    p = p_sector.where(n_sector >= min_sector, p_universo)
    return (p * 100).where(valores.notna())


def percentil_metrica(df: pd.DataFrame, m: dict, min_sector: int) -> pd.Series:
    v = pd.to_numeric(df[m["columna"]], errors="coerce").astype(float)
    if m.get("solo_positivos"):
        v = v.where(v > 0)
    v = v.where(~df["Sector"].isin(m.get("no_aplica", [])))
    if not m["mayor_es_mejor"]:
        v = -v
    return percentil(v, df["Sector"], min_sector)


def puntaje_eje(df: pd.DataFrame, grupos: list[dict], min_sector: int, min_grupos: int) -> tuple[pd.Series, pd.DataFrame]:
    """Puntaje del eje (promedio de sus grupos) y los percentiles de cada métrica."""
    pcts = pd.DataFrame(index=df.index)
    puntajes_grupo = {}
    for g in grupos:
        cols = []
        for m in g["metricas"]:
            pcts[m["columna"]] = percentil_metrica(df, m, min_sector)
            cols.append(m["columna"])
        puntajes_grupo[g["nombre"]] = pcts[cols].mean(axis=1, skipna=True)
    por_grupo = pd.DataFrame(puntajes_grupo)
    eje = por_grupo.mean(axis=1, skipna=True).where(por_grupo.notna().sum(axis=1) >= min_grupos)
    return eje, pcts.join(por_grupo.add_prefix("Grupo_"))


def base(datos: Datos) -> pd.DataFrame:
    ult = ultimo_periodo(datos.indicadores).rename(columns={"PeriodEnd": "UltimoPeriodo"})
    val = datos.valoracion.drop(columns=["PeriodEnd"])
    df = datos.empresas.merge(val, on="Symbol", how="inner").merge(ult, on="Symbol", how="left")
    return df.reset_index(drop=True)


def calcular(datos: Datos, cfg: dict) -> pd.DataFrame:
    s = cfg["screening"]
    min_sector = cfg["general"]["min_empresas_sector"]
    df = base(datos)
    calidad, pc = puntaje_eje(df, cfg["calidad"], min_sector, s["min_grupos_calidad"])
    valor, pv = puntaje_eje(df, cfg["valor"], min_sector, s["min_grupos_valor"])
    df["Calidad"] = calidad
    df["Valor"] = valor
    df["Puntaje"] = s["peso_calidad"] * calidad + s["peso_valor"] * valor
    df = pd.concat([df, pc.add_prefix("pct_"), pv.add_prefix("pct_")], axis=1)
    df["Alertas"] = alertas(df, cfg["alertas"])
    df["RankGlobal"] = df["Puntaje"].rank(ascending=False, method="min")
    df["RankSector"] = df.groupby("Sector")["Puntaje"].rank(ascending=False, method="min")
    df["EmpresasSector"] = df.groupby("Sector")["Puntaje"].transform("count")
    return df.sort_values("Puntaje", ascending=False, na_position="last").reset_index(drop=True)


def alertas(df: pd.DataFrame, a: dict) -> pd.Series:
    """Texto con los valores extremos de cada empresa, para revisarlos antes de confiar en el puntaje."""
    reglas = [
        (f"P/E < {a['pe_minimo']:g}x", (df["PE"] > 0) & (df["PE"] < a["pe_minimo"])),
        (f"FCF yield > {a['fcf_yield_maximo']:.0%}", df["FCFYield"] > a["fcf_yield_maximo"]),
        (f"crec. ingresos > {a['crecimiento_ingresos_maximo']:.0%}", df["Crec_Ingresos_TTM"] > a["crecimiento_ingresos_maximo"]),
        (f"ROE > {a['roe_maximo']:.0%}", df["ROE"] > a["roe_maximo"]),
        ("acciones s/verificar", df["SharesCheck"] == "sin_verificar"),
        ("precio desactualizado", df["PriceDate"] < df["PriceDate"].max()),
    ]
    out = pd.Series("", index=df.index)
    for texto, mask in reglas:
        out = out.where(~mask.fillna(False), (out + "; " + texto).str.lstrip("; ").str.replace("; ", " · "))
    return out


COLUMNAS_TABLA = [
    ("#", "RankGlobal", pg.puntos, "r"),
    ("Símbolo", "Symbol", pg.texto, "l"),
    ("Empresa", "Name", pg.texto, "l nm"),
    ("Sector", "Sector", pg.texto, "l"),
    ("Cap.", "MarketCap", pg.usd, "r"),
    ("Calidad", "Calidad", pg.puntos, "r"),
    ("Valor", "Valor", pg.puntos, "r"),
    ("Puntaje", "Puntaje", pg.puntos, "r"),
    ("ROE", "ROE", pg.pct, "r"),
    ("Marg. op.", "OperatingMargin", pg.pct, "r"),
    ("DN/EBITDA", "NetDebtToEBITDA", pg.mult, "r"),
    ("Crec. ing.", "Crec_Ingresos_TTM", pg.pct, "r"),
    ("P/E", "PE", pg.mult, "r"),
    ("EV/EBITDA", "EV_EBITDA", pg.mult, "r"),
    ("FCF yield", "FCFYield", pg.pct, "r"),
    ("Revisar", "Alertas", pg.texto, "l nm"),
]


def figura_dispersion(df: pd.DataFrame) -> go.Figure:
    sectores = sorted(df["Sector"].unique())
    fig = go.Figure()
    for sec in sectores:
        d = df[df["Sector"] == sec]
        fig.add_trace(
            go.Scatter(
                x=d["Valor"],
                y=d["Calidad"],
                mode="markers",
                name=sec,
                marker=dict(color=pg.color_sector(sec, sectores), size=7, opacity=0.8),
                text=d["Symbol"] + " · " + d["Name"],
                hovertemplate="%{text}<br>Valor %{x:.0f} · Calidad %{y:.0f}<extra></extra>",
            )
        )
    fig.add_hline(y=50, line_dash="dot", line_color="#aaa")
    fig.add_vline(x=50, line_dash="dot", line_color="#aaa")
    fig.update_xaxes(title="Valor (más alto = más barata dentro de su sector)", range=[0, 100])
    fig.update_yaxes(title="Calidad (más alto = mejor negocio dentro de su sector)", range=[0, 100])
    return fig


def informe(df: pd.DataFrame, cfg: dict, fecha: str) -> str:
    s = cfg["screening"]
    ok = df.dropna(subset=["Puntaje"])
    grupos_c = ", ".join(g["nombre"] for g in cfg["calidad"])
    grupos_v = ", ".join(g["nombre"] for g in cfg["valor"])
    metodo = (
        f"<p>Cada métrica se convierte en un percentil (0–100) <b>dentro del sector</b> de la empresa. "
        f"<b>Calidad</b> promedia los grupos: {grupos_c}. <b>Valor</b> promedia: {grupos_v}. "
        f"El puntaje es {s['peso_calidad']:.0%} calidad + {s['peso_valor']:.0%} valor. Las métricas que no tienen "
        f"sentido para un sector (p. ej. deuda neta/EBITDA en financieras) se omiten, y un múltiplo con pérdidas "
        f"se trata como dato ausente.</p>"
        f'<div class="aviso"><b>Cómo leerlo.</b> Es una herramienta para priorizar qué estudiar, no una '
        f"recomendación de compra. Las empresas sin capitalización (varias clases de acciones o datos de acciones "
        f"inconsistentes) no tienen valor ni puntaje. Los fundamentales son los últimos reportados "
        f"y reexpresados; el universo son las empresas actuales del índice.</div>"
    )
    top = ok.head(s["top_general"])
    bloques = [
        pg.seccion("Método", metodo),
        pg.seccion(
            f"Calidad vs. valor ({len(ok)} empresas con puntaje)",
            pg.grafico(figura_dispersion(ok), 520),
            "Arriba a la derecha: buen negocio y barato frente a su sector.",
        ),
        pg.seccion(f"Top {s['top_general']} global", pg.tabla(top, COLUMNAS_TABLA)),
    ]
    for sec in sorted(ok["Sector"].unique()):
        d = ok[ok["Sector"] == sec].head(s["top_por_sector"])
        bloques.append(pg.seccion(f"{sec} · top {len(d)} de {int(d['EmpresasSector'].iloc[0])}", pg.tabla(d, COLUMNAS_TABLA)))
    sin = df[df["Puntaje"].isna()]
    if len(sin):
        det = ", ".join(sin["Symbol"])
        bloques.append(pg.seccion(f"Sin puntaje ({len(sin)})", f"<p>{det}</p>", "Faltan datos de valor o de calidad."))
    return pg.pagina("Screening · Calidad y valor", f"S&P 500 · datos al {fecha}", bloques, "Generado a partir de los CSV del pipeline.")
