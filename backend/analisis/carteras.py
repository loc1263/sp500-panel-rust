# Carteras de gestores (13F): emparejamiento de emisores con el S&P 500, cambios entre trimestres y consenso.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import re
from collections import defaultdict

import pandas as pd

from .exportar import valor

MAYUSCULAS = {"LLC", "LP", "NV", "SA", "AG", "PLC", "ETF", "USA", "US", "ADR", "REIT", "SE", "KK", "UK"}


def normalizar(nombre: str, cfg: dict) -> str:
    """Clave comparable de un nombre de emisor: sin puntuación, abreviaturas expandidas y sin sufijos societarios."""
    c = cfg["carteras"]
    texto = re.sub(r"\(.*?\)", " ", nombre.upper())  # "(Class A)" y similares
    texto = re.sub(r"[-/]", " ", texto)
    texto = re.sub(r"[^A-Z0-9 ]", "", texto)
    abreviaturas = c["abreviaturas"]
    fichas = [abreviaturas.get(t, t) for t in texto.split()]
    if "FORMERLY" in fichas:  # "ELEVANCE HEALTH INC FORMERLY ANTHEM": se queda con el nombre actual
        fichas = fichas[: fichas.index("FORMERLY")]
    sufijos = set(c["sufijos"])
    while fichas and fichas[-1] in sufijos:
        fichas.pop()
    while fichas and fichas[0] == "THE":
        fichas.pop(0)
    return " ".join(fichas)


def construir_mapa(empresas: pd.DataFrame, cfg: dict) -> dict[str, str]:
    """Nombre normalizado -> símbolo del S&P 500. Con varias clases (Alphabet A y C) queda la primera de la lista."""
    mapa: dict[str, str] = {}
    for simbolo, nombre in zip(empresas["Symbol"], empresas["Name"], strict=True):
        mapa.setdefault(normalizar(nombre, cfg), simbolo)
    # Las equivalencias manuales (ya normalizadas) tienen prioridad.
    for clave, simbolo in cfg["carteras"]["alias"].items():
        mapa[normalizar(clave, cfg)] = simbolo
    return mapa


def emparejar(bruto: str, mapa: dict[str, str], cfg: dict) -> str | None:
    """Símbolo del S&P 500 para el nombre de un 13F, o None. Si no hay coincidencia exacta y el nombre llega al
    límite de ancho del formulario (cortado a ~30 caracteres), se acepta el único nombre del S&P que lo continúa."""
    clave = normalizar(bruto, cfg)
    if clave in mapa:
        return mapa[clave]
    if len(bruto) >= cfg["carteras"]["ancho_nombre_13f"] - 2:
        candidatos = {t for k, t in mapa.items() if k.startswith(clave + " ") or k.startswith(clave)}
        if len(candidatos) == 1:
            return candidatos.pop()
        # El nombre cortado puede arrastrar un fragmento del sufijo ("... ENTERTAINMENT IN").
        recortes = {t for k, t in mapa.items() if clave.startswith(k + " ") and len(clave) - len(k) <= 4}
        if len(recortes) == 1:
            return recortes.pop()
    return None


def slug(texto: str) -> str:
    """Identificador para la dirección de la página: "Warren Buffett" -> "warren-buffett"."""
    return re.sub(r"[^a-z0-9]+", "-", texto.lower()).strip("-")


def nombre_visible(bruto: str) -> str:
    """Los 13F traen los nombres en mayúsculas; se pasan a formato de título salvo siglas conocidas."""
    if bruto != bruto.upper():
        return bruto
    return " ".join(p if p in MAYUSCULAS else p.capitalize() for p in bruto.split())


def agregar_emisores(
    posiciones: pd.DataFrame, mapa: dict[str, str], nombres: dict[str, str], cfg: dict
) -> pd.DataFrame:
    """Posiciones de un gestor en un trimestre, una fila por emisor (se unen las clases de acciones)."""
    sin_opciones = posiciones[posiciones["PutCall"].isna()].copy()
    sin_opciones["clave"] = sin_opciones["Issuer"].map(lambda n: normalizar(n, cfg))
    emparejados = {n: emparejar(n, mapa, cfg) for n in sin_opciones["Issuer"].unique()}
    sin_opciones["ticker"] = sin_opciones["Issuer"].map(emparejados)
    # Sin ticker, el emisor se identifica por su nombre normalizado.
    sin_opciones["id"] = sin_opciones["ticker"].fillna(sin_opciones["clave"])
    grupos = []
    for ident, g in sin_opciones.groupby("id", sort=False):
        mayor = g.sort_values("Value", ascending=False).iloc[0]
        ticker = mayor["ticker"] if pd.notna(mayor["ticker"]) else None
        grupos.append(
            {
                "id": ident,
                "ticker": ticker,
                "emisor": nombres.get(ticker) if ticker else nombre_visible(mayor["Issuer"]),
                "clases": ", ".join(sorted({str(c) for c in g["Class"].dropna()}))[:60],
                "valor": float(g["Value"].sum()),
                "acciones": float(g["Shares"].sum()),
                "tipo": mayor["ShareType"],
            }
        )
    df = pd.DataFrame(grupos, columns=["id", "ticker", "emisor", "clases", "valor", "acciones", "tipo"])
    return df.sort_values("valor", ascending=False).reset_index(drop=True)


def texto_o_none(x) -> str | None:
    """Pandas convierte los None de una columna de texto en NaN; el JSON necesita None."""
    return x if isinstance(x, str) else None


def factor_splits(splits: pd.DataFrame, ticker: str | None, desde: pd.Timestamp, hasta: pd.Timestamp) -> float:
    """Factor acumulado de los splits de `ticker` posteriores a `desde` y hasta `hasta` (incluido)."""
    if not isinstance(ticker, str) or splits.empty:
        return 1.0
    s = splits[(splits["Symbol"] == ticker) & (splits["Date"] > desde) & (splits["Date"] <= hasta)]
    return float((s["Numerator"] / s["Denominator"]).prod()) if len(s) else 1.0


def cambios(
    anterior: pd.DataFrame,
    actual: pd.DataFrame,
    splits: pd.DataFrame,
    f_ant: pd.Timestamp,
    f_act: pd.Timestamp,
    tol: float,
) -> tuple[dict[str, dict], list[dict]]:
    """Estado de cada posición actual frente al trimestre anterior y lista de las vendidas por completo."""
    previas = dict(zip(anterior["id"], anterior["acciones"], strict=True))
    estados: dict[str, dict] = {}
    for f in actual.itertuples():
        if f.id not in previas:
            estados[f.id] = {"estado": "nueva", "variacion": None}
            continue
        # Las acciones del trimestre anterior se expresan con los splits ocurridos desde entonces.
        antes = previas[f.id] * factor_splits(splits, f.ticker, f_ant, f_act)
        var = f.acciones / antes - 1 if antes > 0 else None
        if var is None or abs(var) <= tol:
            estado = "igual"
        else:
            estado = "aumentada" if var > 0 else "reducida"
        estados[f.id] = {"estado": estado, "variacion": valor(var, 4)}
    ids_actuales = set(actual["id"])
    vendidas = [
        {"ticker": texto_o_none(f.ticker), "emisor": f.emisor, "valor_anterior": valor(f.valor, 0)}
        for f in anterior.itertuples()
        if f.id not in ids_actuales
    ]
    return estados, vendidas


def periodo_ts(texto: str) -> pd.Timestamp:
    return pd.Timestamp(texto)


def construir(
    carteras: pd.DataFrame,
    empresas: pd.DataFrame,
    splits: pd.DataFrame,
    cfg: dict,
    gestores_cfg: list[dict],
    progreso=None,
) -> dict[str, object]:
    """Archivos JSON del contrato para la sección de carteras: ruta relativa -> contenido."""
    c = cfg["carteras"]
    mapa = construir_mapa(empresas, cfg)
    nombres = dict(zip(empresas["Symbol"], empresas["Name"], strict=True))
    config_gestores = {int(g["cik"]): g for g in gestores_cfg}
    ultimo_global = carteras["Period"].max()
    limite = (periodo_ts(ultimo_global) - pd.Timedelta(days=c["max_antiguedad_dias"])).strftime("%Y-%m-%d")

    salida: dict[str, object] = {}
    resumenes = []
    por_ticker: dict[str, list] = defaultdict(list)
    consenso: dict[str, dict] = {}
    movimientos: dict[str, dict] = {}
    gestores = list(carteras.groupby("CIK", sort=False))

    for n, (cik, datos_g) in enumerate(gestores, 1):
        if progreso:
            progreso(n, len(gestores))
        info = config_gestores.get(int(cik), {})
        periodos = sorted(datos_g["Period"].unique())
        por_periodo = {p: agregar_emisores(datos_g[datos_g["Period"] == p], mapa, nombres, cfg) for p in periodos}

        historial = []
        previo, f_prev = None, None
        for p in periodos:
            act = por_periodo[p]
            f_act = periodo_ts(p)
            total = float(act["valor"].sum())
            estados, vendidas = (
                ({}, []) if previo is None else cambios(previo, act, splits, f_prev, f_act, c["tolerancia_cambio"])
            )
            posiciones = []
            for f in act.itertuples():
                e = estados.get(f.id, {"estado": None, "variacion": None})
                posiciones.append(
                    {
                        "ticker": texto_o_none(f.ticker),
                        "emisor": f.emisor,
                        "clases": f.clases,
                        "valor": valor(f.valor, 0),
                        "acciones": valor(f.acciones, 0),
                        "peso": valor(f.valor / total, 6) if total else None,
                        "estado": e["estado"],
                        "variacion": e["variacion"],
                    }
                )
            filas_p = datos_g[datos_g["Period"] == p]
            historial.append(
                {
                    "periodo": p,
                    "presentado": filas_p["Filed"].iloc[0],
                    "valor_total": valor(total, 0),
                    "n_posiciones": len(act),
                    "n_opciones": int(filas_p["PutCall"].notna().sum()),
                    "valor_sp500": valor(float(act.loc[act["ticker"].notna(), "valor"].sum()), 0),
                    "posiciones": posiciones,
                    "vendidas": vendidas,
                }
            )
            previo, f_prev = act, f_act

        ultimo = historial[-1]
        vigente = ultimo["periodo"] >= limite
        pos = ultimo["posiciones"]
        resumenes.append(
            {
                "id": str(cik),
                "slug": slug(info.get("persona") or datos_g["Manager"].iloc[0]),
                "nombre": info.get("nombre", datos_g["Manager"].iloc[0]),
                "persona": info.get("persona", ""),
                "cik": int(cik),
                "ultimo_periodo": ultimo["periodo"],
                "presentado": ultimo["presentado"],
                "vigente": vigente,
                "valor_total": ultimo["valor_total"],
                "n_posiciones": ultimo["n_posiciones"],
                "concentracion_top10": valor(sum(p["peso"] or 0 for p in pos[:10]), 4),
                "pct_sp500": valor((ultimo["valor_sp500"] or 0) / ultimo["valor_total"], 4)
                if ultimo["valor_total"]
                else None,
                "top": [{"ticker": p["ticker"], "emisor": p["emisor"], "peso": p["peso"]} for p in pos[:5]],
                "n_nuevas": sum(1 for p in pos if p["estado"] == "nueva"),
                "n_vendidas": len(ultimo["vendidas"]),
            }
        )
        salida[f"carteras/{cik}.json"] = {
            "id": str(cik),
            "slug": resumenes[-1]["slug"],
            "nombre": resumenes[-1]["nombre"],
            "persona": resumenes[-1]["persona"],
            "vigente": vigente,
            "periodos": historial,
        }

        # Índices para las páginas de consenso y para la ficha de cada empresa (solo gestores vigentes).
        if not vigente:
            continue
        for p in pos:
            clave = p["ticker"] or p["emisor"]
            reg = consenso.setdefault(
                clave, {"ticker": p["ticker"], "emisor": p["emisor"], "valor": 0.0, "gestores": []}
            )
            reg["valor"] += p["valor"] or 0
            reg["gestores"].append(
                {
                    "slug": resumenes[-1]["slug"],
                    "nombre": resumenes[-1]["nombre"],
                    "peso": p["peso"],
                    "estado": p["estado"],
                }
            )
            if p["ticker"]:
                por_ticker[p["ticker"]].append(
                    {
                        "slug": resumenes[-1]["slug"],
                        "nombre": resumenes[-1]["nombre"],
                        "persona": resumenes[-1]["persona"],
                        "peso": p["peso"],
                        "estado": p["estado"],
                    }
                )
            m = movimientos.setdefault(
                clave,
                {
                    "ticker": p["ticker"],
                    "emisor": p["emisor"],
                    "nuevas": 0,
                    "aumentadas": 0,
                    "reducidas": 0,
                    "vendidas": 0,
                },
            )
            if p["estado"] == "nueva":
                m["nuevas"] += 1
            elif p["estado"] == "aumentada":
                m["aumentadas"] += 1
            elif p["estado"] == "reducida":
                m["reducidas"] += 1
        for v in ultimo["vendidas"]:
            clave = v["ticker"] or v["emisor"]
            m = movimientos.setdefault(
                clave,
                {
                    "ticker": v["ticker"],
                    "emisor": v["emisor"],
                    "nuevas": 0,
                    "aumentadas": 0,
                    "reducidas": 0,
                    "vendidas": 0,
                },
            )
            m["vendidas"] += 1

    repetidas = sorted(
        (r for r in consenso.values() if len(r["gestores"]) >= 2), key=lambda r: (-len(r["gestores"]), -r["valor"])
    )
    compras = sorted(
        (m for m in movimientos.values() if m["nuevas"] + m["aumentadas"] > 0),
        key=lambda m: -(m["nuevas"] + m["aumentadas"] - m["reducidas"] - m["vendidas"]),
    )
    ventas = sorted(
        (m for m in movimientos.values() if m["reducidas"] + m["vendidas"] > 0),
        key=lambda m: -(m["reducidas"] + m["vendidas"] - m["nuevas"] - m["aumentadas"]),
    )
    n = c["consenso_top"]
    salida["carteras.json"] = {
        "gestores": resumenes,
        "ultimo_periodo": ultimo_global,
        "repetidas": [{**r, "n_gestores": len(r["gestores"]), "valor": valor(r["valor"], 0)} for r in repetidas[:n]],
        "compras": compras[:n],
        "ventas": ventas[:n],
        "por_ticker": dict(por_ticker),
    }
    return salida
