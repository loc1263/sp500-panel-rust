# Screening por calidad y valor: puntajes por percentil dentro del sector.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import pandas as pd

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


def puntaje_eje(
    df: pd.DataFrame, grupos: list[dict], min_sector: int, min_grupos: int
) -> tuple[pd.Series, pd.DataFrame]:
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
        (
            f"crec. ingresos > {a['crecimiento_ingresos_maximo']:.0%}",
            df["Crec_Ingresos_TTM"] > a["crecimiento_ingresos_maximo"],
        ),
        (f"ROE > {a['roe_maximo']:.0%}", df["ROE"] > a["roe_maximo"]),
        ("acciones s/verificar", df["SharesCheck"] == "sin_verificar"),
        ("acciones: promedio diluido", df["SharesCheck"] == "promedio_diluido"),
        ("precio desactualizado", df["PriceDate"] < df["PriceDate"].max()),
    ]
    out = pd.Series("", index=df.index)
    for texto, mask in reglas:
        out = out.where(~mask.fillna(False), (out + "; " + texto).str.lstrip("; ").str.replace("; ", " · "))
    return out
