# Exportación de los resultados a JSON para el frontend (contrato de datos versionado).
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import datetime as dt
import json
from pathlib import Path

import numpy as np
import pandas as pd

from . import riesgo
from .datos import Datos

VERSION_CONTRATO = 1

# Clave JSON -> columna del DataFrame del screening; es el contrato con el frontend.
CAMPOS_EMPRESA = {
    "simbolo": "Symbol",
    "nombre": "Name",
    "sector": "Sector",
    "subindustria": "SubIndustry",
    "precio": "Price",
    "fecha_precio": "PriceDate",
    "capitalizacion": "MarketCap",
    "acciones": "SharesCheck",
    "ultimo_periodo": "UltimoPeriodo",
    "puntaje": "Puntaje",
    "calidad": "Calidad",
    "valor": "Valor",
    "rank_global": "RankGlobal",
    "rank_sector": "RankSector",
    "empresas_sector": "EmpresasSector",
    "pe": "PE",
    "ps": "PS",
    "pb": "PB",
    "ev_ebitda": "EV_EBITDA",
    "fcf_yield": "FCFYield",
    "rend_dividendo": "DividendYield",
    "rend_recompras": "BuybackYield",
    "rend_accionista": "RendimientoAccionista",
    "roe": "ROE",
    "roa": "ROA",
    "margen_bruto": "GrossMargin",
    "margen_operativo": "OperatingMargin",
    "margen_neto": "NetMargin",
    "margen_fcf": "FCFMargin",
    "deuda_neta_ebitda": "NetDebtToEBITDA",
    "cobertura_intereses": "InterestCoverage",
    "pasivos_activos": "LiabilitiesToAssets",
    "razon_corriente": "CurrentRatio",
    "crec_ingresos": "Crec_Ingresos_TTM",
    "crec_utilidad_op": "Crec_UtilidadOp_TTM",
    "estab_margen_op": "Estab_MargenOp",
}

CAMPOS_RIESGO = {
    "sesiones": "Sesiones",
    "retorno_1a": "Retorno_1A",
    "retorno_3a": "Retorno_3A",
    "cagr": "CAGR",
    "vol": "Vol",
    "vol_1a": "Vol_1A",
    "sharpe": "Sharpe",
    "max_dd": "MaxDD",
    "calmar": "Calmar",
    "beta": "Beta",
    "corr_mercado": "Corr_Mercado",
    "mov_extremos": "Mov_Extremos",
}

# Clave JSON -> columna de la tabla trimestral de indicadores.
CAMPOS_TRIMESTRE = {
    "fin": "PeriodEnd",
    "periodo": "FiscalPeriod",
    "ingresos_q": "Revenue_Q",
    "utilidad_neta_q": "NetIncome_Q",
    "margen_bruto": "GrossMargin",
    "margen_operativo": "OperatingMargin",
    "margen_neto": "NetMargin",
    "margen_fcf": "FCFMargin",
    "utilidad_neta_ttm": "NetIncome_TTM",
    "fcf_ttm": "FCF_TTM",
    "ebitda_ttm": "EBITDA_TTM",
    "deuda_neta_ebitda": "NetDebtToEBITDA",
    "razon_corriente": "CurrentRatio",
    "cobertura_intereses": "InterestCoverage",
}


def valor(x, decimales: int = 6):
    """Convierte a un tipo serializable en JSON; los datos ausentes o no finitos pasan a null."""
    if x is None:
        return None
    if isinstance(x, (pd.Timestamp, dt.date)):
        return None if pd.isna(x) else x.strftime("%Y-%m-%d")
    if isinstance(x, (bool, np.bool_)):
        return bool(x)
    if isinstance(x, (int, np.integer)):
        return int(x)
    if isinstance(x, (float, np.floating)):
        return round(float(x), decimales) if np.isfinite(x) else None
    return None if x is pd.NA or (not isinstance(x, str) and pd.isna(x)) else x


def alinear(serie: pd.Series, fechas: pd.Index, decimales: int = 4) -> list:
    """Valores de `serie` en cada fecha de `fechas`; null donde no hay dato."""
    return [valor(v, decimales) for v in serie.reindex(fechas).tolist()]


def empresa(fila: pd.Series, est_fila: pd.Series | None) -> dict:
    d = {clave: valor(fila[col]) for clave, col in CAMPOS_EMPRESA.items()}
    d["alertas"] = [a for a in str(fila["Alertas"]).split(" · ") if a and a != "nan"]
    for clave, col in CAMPOS_RIESGO.items():
        d[clave] = valor(est_fila[col]) if est_fila is not None else None
    return d


def ficha(simbolo: str, fila: pd.Series, datos: Datos, fechas: pd.Index, cfg: dict) -> dict:
    ind = datos.indicadores[datos.indicadores["Symbol"] == simbolo].sort_values("PeriodEnd")
    perfil = []
    for eje, grupos in (("Calidad", cfg["calidad"]), ("Valor", cfg["valor"])):
        for g in grupos:
            for m in g["metricas"]:
                p = fila.get(f"pct_{m['columna']}")
                if pd.notna(p):
                    perfil.append({"eje": eje, "grupo": g["nombre"], "metrica": m["columna"], "percentil": valor(p, 1)})
    return {
        "simbolo": simbolo,
        "precio": {
            "cierre": alinear(datos.cierre[simbolo], fechas),
            "ajustado": alinear(datos.ajustado[simbolo], fechas),
        },
        "trimestres": [{k: valor(r[c]) for k, c in CAMPOS_TRIMESTRE.items()} for _, r in ind.iterrows()],
        "perfil": perfil,
    }


def mercado(datos: Datos, est: pd.DataFrame, fechas: pd.Index, cfg: dict) -> dict:
    ref = riesgo.referencia(datos, cfg)
    indice = ref.indice
    resumen = riesgo.resumen_sector(est)
    corr = riesgo.correlacion_sectores(datos, est)
    return {
        "referencia": {"nombre": ref.nombre, "tasa_libre": valor(ref.tasa_libre), "fuente_tasa": ref.fuente_tasa},
        "indice": alinear(indice, fechas, 3),
        "caida": alinear(riesgo.curva_caida(indice), fechas),
        "sectores": [
            {
                "sector": r["Sector"],
                "empresas": int(r["Empresas"]),
                "cagr": valor(r["CAGR"]),
                "vol": valor(r["Vol"]),
                "sharpe": valor(r["Sharpe"]),
                "max_dd": valor(r["MaxDD"]),
                "beta": valor(r["Beta"]),
            }
            for _, r in resumen.iterrows()
        ],
        "correlacion": {
            "sectores": [str(s) for s in corr.columns],
            "matriz": [[valor(v, 3) for v in fila] for fila in corr.values.tolist()],
        },
    }


def construir(
    datos: Datos, df: pd.DataFrame, est: pd.DataFrame, cfg: dict, fecha: str, progreso=None, extras: dict | None = None
) -> dict[str, object]:
    """Devuelve ruta relativa -> contenido JSON de todos los archivos del contrato."""
    fechas = datos.cierre.index
    est_por_simbolo = est.set_index("Symbol")
    salida: dict[str, object] = {}

    empresas = []
    for i, (_, fila) in enumerate(df.iterrows(), 1):
        if progreso:
            progreso(i, len(df))
        s = fila["Symbol"]
        empresas.append(empresa(fila, est_por_simbolo.loc[s] if s in est_por_simbolo.index else None))
        salida[f"fichas/{s}.json"] = ficha(s, fila, datos, fechas, cfg)
    salida["empresas.json"] = empresas

    sc, rk = cfg["screening"], cfg["riesgo"]
    salida["meta.json"] = {
        "version": VERSION_CONTRATO,
        "generado": dt.datetime.now(dt.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "fecha_datos": fecha,
        "empresas": len(empresas),
        "con_puntaje": int(df["Puntaje"].notna().sum()),
        "tiene_carteras": bool(extras),
        "fechas": [f.strftime("%Y-%m-%d") for f in fechas],
        "sectores": sorted(df["Sector"].dropna().unique().tolist()),
        "parametros": {
            "peso_calidad": sc["peso_calidad"],
            "peso_valor": sc["peso_valor"],
            "grupos_calidad": [g["nombre"] for g in cfg["calidad"]],
            "grupos_valor": [g["nombre"] for g in cfg["valor"]],
            "tasa_libre_riesgo": valor(riesgo.referencia(datos, cfg).tasa_libre),
            "dias_bolsa_anio": rk["dias_bolsa_anio"],
            "min_sesiones": rk["min_sesiones"],
            "umbral_alerta_diaria": rk["umbral_alerta_diaria"],
            "top_general": sc["top_general"],
            "top_por_sector": sc["top_por_sector"],
            "cantidad_extremos": rk["cantidad_extremos"],
        },
    }
    salida["mercado.json"] = mercado(datos, est, fechas, cfg)
    salida.update(extras or {})
    return salida


def escribir(carpeta: Path, contenido: dict[str, object]) -> int:
    """Escribe el contrato en `carpeta`, reemplazando lo anterior. Devuelve la cantidad de archivos."""
    for ruta in [*carpeta.glob("fichas/*.json"), *carpeta.glob("carteras/*.json"), carpeta / "carteras.json"]:
        ruta.unlink(missing_ok=True)
    for relativa, obj in contenido.items():
        destino = carpeta / relativa
        destino.parent.mkdir(parents=True, exist_ok=True)
        # allow_nan=False: un NaN que se escape falla aquí y no produce un JSON inválido para el navegador.
        destino.write_text(
            json.dumps(obj, ensure_ascii=False, separators=(",", ":"), allow_nan=False), encoding="utf-8"
        )
    return len(contenido)
