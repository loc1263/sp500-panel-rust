# Carga de los CSV del pipeline y cálculo de las métricas derivadas que usan los análisis.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import tomllib
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
import pandas as pd

RAIZ = Path(__file__).resolve().parent.parent
CONFIG_PIPELINE = RAIZ / "config.toml"
CONFIG_ANALISIS = Path(__file__).resolve().parent / "config.toml"


def leer_toml(ruta: Path) -> dict:
    with open(ruta, "rb") as f:
        return tomllib.load(f)


@dataclass
class Datos:
    empresas: pd.DataFrame  # Symbol, Name, Sector, SubIndustry
    valoracion: pd.DataFrame  # una fila por símbolo
    indicadores: pd.DataFrame  # una fila por símbolo y trimestre fiscal, con métricas derivadas
    cierre: pd.DataFrame  # fechas x símbolos, Close (ajustado por splits)
    ajustado: pd.DataFrame  # fechas x símbolos, AdjClose (incluye dividendos)
    referencias: pd.DataFrame  # fechas x símbolos de referencia (índice, tasa), columna Close; puede estar vacío
    carteras: pd.DataFrame | None = None  # posiciones de los 13F; None si no se descargaron
    splits: pd.DataFrame = field(default_factory=pd.DataFrame)  # Symbol, Date, Numerator, Denominator


def _ruta(cfg_pipeline: dict, seccion: str, clave: str) -> Path:
    return RAIZ / cfg_pipeline[seccion][clave]


def agregar_derivadas(ind: pd.DataFrame, cfg: dict) -> pd.DataFrame:
    """Crecimiento de los últimos 12 meses y estabilidad del margen operativo, por símbolo."""
    ind = ind.sort_values(["Symbol", "PeriodEnd"]).copy()
    g = ind.groupby("Symbol", sort=False)
    # Un año atrás = 4 trimestres fiscales; solo es válido si las fechas distan ~1 año.
    separacion = (ind["PeriodEnd"] - g["PeriodEnd"].shift(4)).dt.days
    mismo_periodo = separacion.between(340, 390)
    for nueva, base in [
        ("Crec_Ingresos_TTM", "Revenue_TTM"),
        ("Crec_UtilidadOp_TTM", "OperatingIncome_TTM"),
        ("Crec_Utilidad_TTM", "NetIncome_TTM"),
    ]:
        previo = g[base].shift(4)
        ind[nueva] = np.where(mismo_periodo & (previo > 0), ind[base] / previo - 1, np.nan)

    s = cfg["screening"]
    ingresos = ind["Revenue_Q"].where(ind["Revenue_Q"] > 0)
    # Desviación estándar del margen trimestral en la ventana configurada (menor = más estable).
    for nueva, utilidad in [("Estab_MargenOp", "OperatingIncome_Q"), ("Estab_MargenNeto", "NetIncome_Q")]:
        ind["_margen_q"] = ind[utilidad] / ingresos
        ind[nueva] = ind.groupby("Symbol", sort=False)["_margen_q"].transform(
            lambda x: x.rolling(s["trimestres_estabilidad"], min_periods=s["min_trimestres_estabilidad"]).std()
        )
    return ind.drop(columns="_margen_q")


def cargar(cfg_pipeline: dict, cfg: dict) -> Datos:
    empresas = pd.read_csv(_ruta(cfg_pipeline, "general", "salida_empresas"), keep_default_na=False)

    val = pd.read_csv(_ruta(cfg_pipeline, "indicadores", "salida_valoracion"), parse_dates=["PriceDate", "PeriodEnd"])
    val["RendimientoAccionista"] = val[["DividendYield", "BuybackYield"]].sum(axis=1, min_count=1)

    ind = pd.read_csv(_ruta(cfg_pipeline, "indicadores", "salida"), parse_dates=["PeriodEnd"])
    ind = agregar_derivadas(ind, cfg)

    px = pd.read_csv(
        _ruta(cfg_pipeline, "precios", "salida"), usecols=["Symbol", "Date", "Close", "AdjClose"], parse_dates=["Date"]
    )
    cierre = px.pivot(index="Date", columns="Symbol", values="Close").sort_index()
    ajustado = px.pivot(index="Date", columns="Symbol", values="AdjClose").sort_index()

    ruta_ref = _ruta(cfg_pipeline, "precios", "salida_referencias")
    if ruta_ref.exists():
        ref = pd.read_csv(ruta_ref, usecols=["Symbol", "Date", "Close"], parse_dates=["Date"])
        referencias = (
            ref.pivot(index="Date", columns="Symbol", values="Close").sort_index() if len(ref) else pd.DataFrame()
        )
    else:
        referencias = pd.DataFrame()

    ruta_carteras = _ruta(cfg_pipeline, "carteras", "salida")
    carteras = (
        pd.read_csv(ruta_carteras, dtype={"CIK": int}, keep_default_na=False, na_values=[""])
        if ruta_carteras.exists()
        else None
    )
    ruta_splits = _ruta(cfg_pipeline, "precios", "salida_splits")
    splits = pd.read_csv(ruta_splits, parse_dates=["Date"]) if ruta_splits.exists() else pd.DataFrame()
    return Datos(empresas, val, ind, cierre, ajustado, referencias, carteras, splits)


def ultimo_periodo(ind: pd.DataFrame) -> pd.DataFrame:
    """Último trimestre fiscal reportado de cada símbolo."""
    return ind.sort_values("PeriodEnd").groupby("Symbol", as_index=False).tail(1).reset_index(drop=True)
