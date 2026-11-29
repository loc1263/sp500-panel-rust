# Riesgo y retorno: retorno anualizado, volatilidad, Sharpe, caída máxima, beta y correlaciones.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import numpy as np
import pandas as pd
import plotly.graph_objects as go
from plotly.subplots import make_subplots

from . import pagina as pg
from .datos import Datos


def retornos(precios: pd.DataFrame) -> pd.DataFrame:
    """Retornos diarios por símbolo; no cruza huecos de datos."""
    return precios.pct_change(fill_method=None)


def cagr(serie: pd.Series) -> float:
    s = serie.dropna()
    if len(s) < 2 or s.iloc[0] <= 0:
        return np.nan
    anios = (s.index[-1] - s.index[0]).days / 365.25
    return (s.iloc[-1] / s.iloc[0]) ** (1 / anios) - 1 if anios > 0 else np.nan


def caida_maxima(serie: pd.Series) -> float:
    s = serie.dropna()
    return float((s / s.cummax() - 1).min()) if len(s) else np.nan


def curva_caida(serie: pd.Series) -> pd.Series:
    s = serie.dropna()
    return s / s.cummax() - 1


def retorno_ventana(serie: pd.Series, sesiones: int) -> float:
    s = serie.dropna()
    return s.iloc[-1] / s.iloc[-1 - sesiones] - 1 if len(s) > sesiones else np.nan


def beta(r: pd.Series, mercado: pd.Series) -> tuple[float, float]:
    """Beta y correlación de `r` frente al mercado, sobre las sesiones en común."""
    d = pd.concat([r, mercado], axis=1, keys=["r", "m"]).dropna()
    if len(d) < 30 or d["m"].var() == 0:
        return np.nan, np.nan
    return d["r"].cov(d["m"]) / d["m"].var(), d["r"].corr(d["m"])


def mercado_equiponderado(ret: pd.DataFrame) -> pd.Series:
    """Referencia de mercado: promedio simple diario de todas las acciones disponibles.

    Solo incluye empresas que hoy están en el índice, así que sobrestima el retorno histórico.
    """
    return ret.mean(axis=1, skipna=True)


def estadisticas(datos: Datos, cfg: dict) -> pd.DataFrame:
    r = cfg["riesgo"]
    k = r["dias_bolsa_anio"]
    ajustado = datos.ajustado
    ret = retornos(ajustado)
    mercado = mercado_equiponderado(ret)
    filas = []
    for sim in ajustado.columns:
        p = ajustado[sim].dropna()
        rs = ret[sim].dropna()
        b, c = beta(ret[sim], mercado)
        crec = cagr(p)
        vol = rs.std() * np.sqrt(k) if len(rs) > 2 else np.nan
        dd = caida_maxima(p)
        filas.append(
            {
                "Symbol": sim,
                "Sesiones": len(p),
                "Retorno_1A": retorno_ventana(p, k),
                "Retorno_3A": retorno_ventana(p, 3 * k),
                "CAGR": crec,
                "Vol": vol,
                "Vol_1A": rs.tail(k).std() * np.sqrt(k) if len(rs) > k else np.nan,
                "Sharpe": (crec - r["tasa_libre_riesgo"]) / vol if vol and vol > 0 else np.nan,
                "MaxDD": dd,
                "Calmar": crec / abs(dd) if dd and dd < 0 else np.nan,
                "Beta": b,
                "Corr_Mercado": c,
                "Mov_Extremos": int((rs.abs() > r["umbral_alerta_diaria"]).sum()),
            }
        )
    est = pd.DataFrame(filas)
    # Con pocas sesiones las métricas anuales no son confiables.
    anuales = ["Retorno_1A", "Retorno_3A", "CAGR", "Vol", "Vol_1A", "Sharpe", "Calmar", "Beta", "Corr_Mercado"]
    est.loc[est["Sesiones"] < r["min_sesiones"], anuales] = np.nan
    return est.merge(datos.empresas, on="Symbol", how="left")


def resumen_sector(est: pd.DataFrame) -> pd.DataFrame:
    g = est.groupby("Sector")
    return pd.DataFrame(
        {
            "Empresas": g["Symbol"].count(),
            "CAGR": g["CAGR"].median(),
            "Vol": g["Vol"].median(),
            "Sharpe": g["Sharpe"].median(),
            "MaxDD": g["MaxDD"].median(),
            "Beta": g["Beta"].median(),
        }
    ).reset_index()


def correlacion_sectores(datos: Datos, est: pd.DataFrame) -> pd.DataFrame:
    ret = retornos(datos.ajustado)
    sector = est.set_index("Symbol")["Sector"]
    por_sector = ret.T.groupby(sector.reindex(ret.columns)).mean().T
    return por_sector.corr()


def figura_dispersion(est: pd.DataFrame) -> go.Figure:
    sectores = sorted(est["Sector"].dropna().unique())
    fig = go.Figure()
    for sec in sectores:
        d = est[(est["Sector"] == sec) & est["CAGR"].notna()]
        fig.add_trace(
            go.Scatter(
                x=d["Vol"],
                y=d["CAGR"],
                mode="markers",
                name=sec,
                marker=dict(color=pg.color_sector(sec, sectores), size=7, opacity=0.8),
                text=d["Symbol"] + " · " + d["Name"],
                customdata=np.stack([d["Sharpe"], d["MaxDD"]], axis=-1),
                hovertemplate="%{text}<br>Retorno anual %{y:.1%} · Volatilidad %{x:.1%}"
                "<br>Sharpe %{customdata[0]:.2f} · Caída máx. %{customdata[1]:.0%}<extra></extra>",
            )
        )
    # Los ejes se acotan a los percentiles 1-99 para que unos pocos casos extremos no aplasten el resto.
    d = est.dropna(subset=["CAGR", "Vol"])
    y_min, y_max = d["CAGR"].quantile(0.01) * 1.15, d["CAGR"].quantile(0.99) * 1.15
    x_min, x_max = d["Vol"].quantile(0.01) * 0.9, d["Vol"].quantile(0.99) * 1.1
    fuera = d[(d["CAGR"] > y_max) | (d["CAGR"] < y_min) | (d["Vol"] > x_max) | (d["Vol"] < x_min)]
    fig.update_xaxes(title="Volatilidad anual", tickformat=".0%", range=[x_min, x_max])
    fig.update_yaxes(title="Retorno anualizado (CAGR)", tickformat=".0%", range=[y_min, y_max])
    if len(fuera):
        txt = ", ".join(f"{r.Symbol} ({r.CAGR:.0%}; vol. {r.Vol:.0%})" for r in fuera.itertuples())
        fig.add_annotation(text=f"Fuera de escala: {txt}", xref="paper", yref="paper", x=0, y=1.08, showarrow=False, font=dict(size=11, color="#5f6c7b"))
    return fig


def figura_correlacion(c: pd.DataFrame) -> go.Figure:
    fig = go.Figure(
        go.Heatmap(
            z=c.values,
            x=c.columns,
            y=c.index,
            zmin=0,
            zmax=1,
            colorscale="Blues",
            text=np.round(c.values, 2),
            texttemplate="%{text}",
            hovertemplate="%{y} / %{x}: %{z:.2f}<extra></extra>",
        )
    )
    fig.update_yaxes(autorange="reversed")
    return fig


def figura_mercado(datos: Datos) -> go.Figure:
    ret = retornos(datos.ajustado)
    indice = (1 + mercado_equiponderado(ret).fillna(0)).cumprod() * 100
    fig = make_subplots(rows=2, cols=1, shared_xaxes=True, row_heights=[0.7, 0.3], vertical_spacing=0.06)
    fig.add_trace(go.Scatter(x=indice.index, y=indice, name="Referencia equiponderada (base 100)", line=dict(color="#1f6feb")), row=1, col=1)
    caida = curva_caida(indice)
    fig.add_trace(go.Scatter(x=caida.index, y=caida, name="Caída desde el máximo", fill="tozeroy", line=dict(color="#d1495b", width=1)), row=2, col=1)
    fig.update_yaxes(title="Índice", row=1, col=1)
    fig.update_yaxes(title="Caída", tickformat=".0%", row=2, col=1)
    return fig


def _tabla_extremos(est, cfg, ascendente: bool) -> str:
    n = cfg["riesgo"]["cantidad_extremos"]
    d = est.dropna(subset=["Sharpe"]).sort_values("Sharpe", ascending=ascendente).head(n)
    return pg.tabla(d, COLUMNAS)


COLUMNAS = [
    ("Símbolo", "Symbol", pg.texto, "l"),
    ("Empresa", "Name", pg.texto, "l nm"),
    ("Sector", "Sector", pg.texto, "l"),
    ("Retorno 1A", "Retorno_1A", pg.pct, "r"),
    ("CAGR", "CAGR", pg.pct, "r"),
    ("Volatilidad", "Vol", pg.pct, "r"),
    ("Sharpe", "Sharpe", pg.num, "r"),
    ("Caída máx.", "MaxDD", pg.pct, "r"),
    ("Beta", "Beta", pg.num, "r"),
    ("Corr. mercado", "Corr_Mercado", pg.num, "r"),
]


def informe(datos: Datos, est: pd.DataFrame, cfg: dict, fecha: str) -> str:
    r = cfg["riesgo"]
    resumen = resumen_sector(est)
    cols_sector = [
        ("Sector", "Sector", pg.texto, "l"),
        ("Empresas", "Empresas", pg.puntos, "r"),
        ("CAGR mediano", "CAGR", pg.pct, "r"),
        ("Volatilidad mediana", "Vol", pg.pct, "r"),
        ("Sharpe mediano", "Sharpe", pg.num, "r"),
        ("Caída máx. mediana", "MaxDD", pg.pct, "r"),
        ("Beta mediano", "Beta", pg.num, "r"),
    ]
    alertas = est[est["Mov_Extremos"] > 0].sort_values("Mov_Extremos", ascending=False)
    cols_alerta = [
        ("Símbolo", "Symbol", pg.texto, "l"),
        ("Empresa", "Name", pg.texto, "l nm"),
        (f"Días con |mov.| > {r['umbral_alerta_diaria']:.0%}", "Mov_Extremos", pg.puntos, "r"),
    ]
    metodo = (
        "<p>Retorno y volatilidad se calculan con el precio ajustado por dividendos y splits "
        f"(retornos diarios, {r['dias_bolsa_anio']} sesiones por año). <b>CAGR</b>: retorno anualizado en la ventana "
        f"disponible. <b>Sharpe</b> = (CAGR − tasa libre de riesgo) / volatilidad, con tasa libre de riesgo "
        f"{r['tasa_libre_riesgo']:.1%}. <b>Beta</b> y <b>correlación</b>: frente a una referencia de mercado "
        "equiponderada formada por las acciones del universo. Las acciones con menos de "
        f"{r['min_sesiones']} sesiones no tienen métricas anuales.</p>"
        '<div class="aviso"><b>Sesgo de supervivencia.</b> El universo son las empresas que hoy están en el S&amp;P 500; '
        "las que salieron del índice en estos años no están, por lo que los retornos históricos resultan más "
        "altos de lo que habría obtenido un inversor en cada momento.</div>"
    )
    bloques = [
        pg.seccion("Método", metodo),
        pg.seccion("Riesgo vs. retorno", pg.grafico(figura_dispersion(est), 520), "Cada punto es una acción; el color indica el sector."),
        pg.seccion("Mercado de referencia y caídas", pg.grafico(figura_mercado(datos), 460)),
        pg.seccion(f"Mayor Sharpe (top {r['cantidad_extremos']})", _tabla_extremos(est, cfg, False)),
        pg.seccion(f"Menor Sharpe (últimas {r['cantidad_extremos']})", _tabla_extremos(est, cfg, True)),
        pg.seccion("Resumen por sector", pg.tabla(resumen.sort_values("Sharpe", ascending=False), cols_sector)),
        pg.seccion(
            "Correlación entre sectores",
            pg.grafico(figura_correlacion(correlacion_sectores(datos, est)), 460),
            "Correlación de los retornos diarios de la cartera equiponderada de cada sector.",
        ),
    ]
    if len(alertas):
        bloques.append(
            pg.seccion(
                f"Movimientos diarios extremos ({len(alertas)} acciones)",
                pg.tabla(alertas.head(20), cols_alerta),
                "Pueden ser reales (resultados, adquisiciones) o errores de datos; conviene revisarlos.",
            )
        )
    return pg.pagina("Riesgo y retorno", f"S&P 500 · {len(est)} acciones · datos al {fecha}", bloques, "Generado a partir de los CSV del pipeline.")
