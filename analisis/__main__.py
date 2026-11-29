# Línea de comandos de los análisis: python -m analisis {screening|riesgo|ficha SIMBOLO...|todo}
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import argparse
import sys
from pathlib import Path

from . import datos as dt
from . import ficha, pagina, riesgo, screening


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="python -m analisis", description="Análisis de los datos del pipeline del S&P 500.")
    ap.add_argument("comando", choices=["screening", "riesgo", "ficha", "todo"])
    ap.add_argument("simbolos", nargs="*", help="símbolos para el comando ficha (p. ej. AAPL MSFT)")
    args = ap.parse_args(argv)
    # La consola de Windows usa cp1252 por defecto y no puede mostrar ✔/✖.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    if args.comando == "ficha" and not args.simbolos:
        ap.error("ficha necesita al menos un símbolo")

    cfg_pipeline = dt.leer_toml(dt.CONFIG_PIPELINE)
    cfg = dt.leer_toml(dt.CONFIG_ANALISIS)
    carpeta = dt.RAIZ / cfg["general"]["carpeta_salida"]
    datos = dt.cargar(cfg_pipeline, cfg)
    fecha = f"{datos.cierre.index.max():%Y-%m-%d}"

    resultados = []
    df = screening.calcular(datos, cfg)
    est = riesgo.estadisticas(datos, cfg)
    guardar_csv = cfg["general"]["guardar_csv"]

    if args.comando in ("screening", "todo"):
        resultados.append(pagina.escribir(carpeta, "screening.html", screening.informe(df, cfg, fecha)))
        if guardar_csv:
            df.drop(columns=[c for c in df.columns if c.startswith("pct_")]).to_csv(carpeta / "screening.csv", index=False)
            resultados.append(carpeta / "screening.csv")
    if args.comando in ("riesgo", "todo"):
        resultados.append(pagina.escribir(carpeta, "riesgo.html", riesgo.informe(datos, est, cfg, fecha)))
        if guardar_csv:
            est.to_csv(carpeta / "riesgo.csv", index=False)
            resultados.append(carpeta / "riesgo.csv")
    if args.comando == "ficha":
        for s in (x.upper() for x in args.simbolos):
            try:
                html = ficha.generar(s, datos, df, est, cfg, fecha)
            except ValueError as e:
                print(f"✖ {e}", file=sys.stderr)
                continue
            resultados.append(pagina.escribir(carpeta, f"ficha_{s}.html", html))

    for r in resultados:
        print(f"✔ {r.relative_to(dt.RAIZ)}")
    return 0 if resultados else 1


if __name__ == "__main__":
    sys.exit(main())
