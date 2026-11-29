# Línea de comandos de los análisis: python -m analisis [exportar]
# Calcula screening y riesgo y escribe los datos en JSON (y CSV) para el frontend.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import argparse
import datetime as dt
import sys
from collections import Counter

from . import carteras, exportar, registro, riesgo, screening
from . import consola as cs
from . import datos as dt_

PASOS = ["datos", "screening", "riesgo", "exportación"]
# Alertas informativas: no dejan la empresa sin capitalización, así que no se registran como aviso.
ALERTAS_INFORMATIVAS = {"acciones s/verificar", "acciones: promedio diluido"}


def ejecutar(con: cs.Consola, cfg_pipeline: dict, cfg: dict) -> None:
    with con.paso("Cargando datos") as p:
        datos = dt_.cargar(cfg_pipeline, cfg)
        fecha = f"{datos.cierre.index.max():%Y-%m-%d}"
        p.detalle(
            f"{cs.miles(len(datos.valoracion))} empresas · {cs.miles(len(datos.cierre))} sesiones hasta {fecha} · "
            f"{cs.miles(len(datos.indicadores))} períodos fiscales"
        )

    with con.paso("Screening (calidad y valor)") as p:
        df = screening.calcular(datos, cfg)
        con_puntaje = int(df["Puntaje"].notna().sum())
        p.detalle(f"{cs.miles(con_puntaje)} de {cs.miles(len(df))} empresas con puntaje")
        for _, fila in df.iterrows():
            alertas = [a for a in str(fila["Alertas"]).split(" · ") if a and a != "nan"]
            graves = [a for a in alertas if a not in ALERTAS_INFORMATIVAS]
            if graves:
                registro.aviso("screening: %s: %s", fila["Symbol"], " · ".join(graves))
            elif alertas:
                registro.info("screening: %s: %s", fila["Symbol"], " · ".join(alertas))
        conteo = Counter(a for t in df["Alertas"].astype(str) for a in t.split(" · ") if a and a != "nan")
        extremas = {k: v for k, v in conteo.items() if k not in ALERTAS_INFORMATIVAS}
        if extremas:
            p.aviso("valores a revisar: " + " · ".join(f"{k} {v}" for k, v in sorted(extremas.items())))
        sin = df[df["Puntaje"].isna()]["Symbol"].tolist()
        if sin:
            p.aviso(f"{len(sin)} empresas sin puntaje (faltan datos de valor o de calidad)")
            registro.aviso("screening: sin puntaje: %s", ", ".join(sin))

    with con.paso("Riesgo y retorno") as p:
        est = riesgo.estadisticas(datos, cfg, p.progreso)
        con_metricas = int(est["Sharpe"].notna().sum())
        p.detalle(f"{cs.miles(con_metricas)} acciones con métricas anuales de {cs.miles(len(est))}")
        cortas = est[est["Sharpe"].isna()]["Symbol"].tolist()
        if cortas:
            p.aviso(
                f"{len(cortas)} acciones con menos de {cfg['riesgo']['min_sesiones']} sesiones: {', '.join(cortas)}"
            )
        mov = est[est["Mov_Extremos"] > 0]
        for _, fila in mov.iterrows():
            registro.aviso("riesgo: %s: %d días con movimiento diario extremo", fila["Symbol"], fila["Mov_Extremos"])
        if len(mov):
            p.aviso(f"{len(mov)} acciones con movimientos diarios extremos")

    extras = None
    if datos.carteras is not None:
        with con.paso("Carteras (13F)") as p:
            gestores_cfg = cfg_pipeline["carteras"]["gestores"]
            extras = carteras.construir(datos.carteras, datos.empresas, datos.splits, cfg, gestores_cfg, p.progreso)
            resumen = extras["carteras.json"]["gestores"]
            vigentes = sum(1 for g in resumen if g["vigente"])
            p.detalle(
                f"{len(resumen)} gestores · {vigentes} con 13F vigente · "
                f"último trimestre {extras['carteras.json']['ultimo_periodo']}"
            )
            for g in resumen:
                registro.info(
                    "carteras: %s: %s posiciones, %.0f%% del valor en el S&P 500",
                    g["nombre"],
                    g["n_posiciones"],
                    100 * (g["pct_sp500"] or 0),
                )
                if not g["vigente"]:
                    p.aviso(f"{g['nombre']}: último 13F del {g['ultimo_periodo']} (no cuenta en el consenso)")
    else:
        registro.aviso("no hay output/carteras.csv: se omite la sección de carteras")

    with con.paso("Exportando JSON") as p:
        web = dt_.RAIZ / cfg["general"]["carpeta_web"]
        n = exportar.escribir(web, exportar.construir(datos, df, est, cfg, fecha, p.progreso, extras))
        p.detalle(f"{cs.miles(n)} archivos JSON → {web.relative_to(dt_.RAIZ).as_posix()}")

    if cfg["general"]["guardar_csv"]:
        with con.paso("Escribiendo CSV") as p:
            carpeta = dt_.RAIZ / cfg["general"]["carpeta_salida"]
            carpeta.mkdir(parents=True, exist_ok=True)
            df.drop(columns=[c for c in df.columns if c.startswith("pct_")]).to_csv(
                carpeta / "screening.csv", index=False
            )
            est.to_csv(carpeta / "riesgo.csv", index=False)
            p.detalle(f"screening.csv y riesgo.csv → {carpeta.relative_to(dt_.RAIZ).as_posix()}")


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        prog="python -m analisis", description="Análisis de los datos del pipeline del S&P 500."
    )
    ap.add_argument(
        "comando", nargs="?", default="exportar", choices=["exportar"], help="exportar: JSON para el frontend"
    )
    ap.parse_args(argv)
    # La consola de Windows usa cp1252 por defecto y no puede mostrar ✔/✖.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")

    cfg_pipeline = dt_.leer_toml(dt_.CONFIG_PIPELINE)
    cfg = dt_.leer_toml(dt_.CONFIG_ANALISIS)
    lg = cfg["log"]
    ruta_log = registro.iniciar(dt_.RAIZ / lg["carpeta"], lg["prefijo"], lg["conservar"])

    con = cs.Consola()
    con.banner(
        "SP500 · Análisis de datos",
        [f"Inicio    {dt.datetime.now():%Y-%m-%d %H:%M:%S}", f"Pasos     {' → '.join(PASOS)}"],
    )
    registro.info("inicio: argumentos %s", argv if argv is not None else sys.argv[1:])

    error = None
    try:
        ejecutar(con, cfg_pipeline, cfg)
    except Exception as e:
        error = f"{type(e).__name__}: {e}"
    ruta = (
        ruta_log.relative_to(dt_.RAIZ.parent).as_posix() if ruta_log.is_relative_to(dt_.RAIZ.parent) else str(ruta_log)
    )
    con.reporte(error, ruta)
    registro.info("terminado %s", "con error" if error else "sin errores")
    return 1 if error else 0


if __name__ == "__main__":
    sys.exit(main())
