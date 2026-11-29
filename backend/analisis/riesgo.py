# Riesgo y retorno: retorno anualizado, volatilidad, Sharpe, caída máxima, beta y correlaciones.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import numpy as np
import pandas as pd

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


def estadisticas(datos: Datos, cfg: dict, progreso=None) -> pd.DataFrame:
    r = cfg["riesgo"]
    k = r["dias_bolsa_anio"]
    ajustado = datos.ajustado
    ret = retornos(ajustado)
    mercado = mercado_equiponderado(ret)
    filas = []
    for i, sim in enumerate(ajustado.columns, 1):
        if progreso:
            progreso(i, ajustado.shape[1])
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
