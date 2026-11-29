# Registro (log) de cada corrida de los análisis, en el mismo formato que el del pipeline en Rust.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import datetime as dt
import logging
import sys
from pathlib import Path

LOGGER = logging.getLogger("analisis")
logging.addLevelName(logging.WARNING, "WARN")  # mismo rótulo que el log del pipeline en Rust
_EXTENSION = ".log"


def a_borrar(nombres: list[str], prefijo: str, conservar: int) -> list[str]:
    """Nombres de log que sobran para conservar los `conservar` más recientes (0 = sin límite).

    El orden alfabético es el cronológico porque la fecha va en el nombre.
    """
    candidatos = sorted(n for n in nombres if n.startswith(f"{prefijo}_") and n.endswith(_EXTENSION))
    if conservar == 0 or len(candidatos) <= conservar:
        return []
    return candidatos[: len(candidatos) - conservar]


def depurar(carpeta: Path, prefijo: str, conservar: int) -> list[str]:
    borrados = []
    for nombre in a_borrar([p.name for p in carpeta.iterdir()], prefijo, conservar):
        try:
            (carpeta / nombre).unlink()
            borrados.append(nombre)
        except OSError:
            pass  # un log que no se puede borrar no debe detener la corrida
    return borrados


def iniciar(carpeta: Path, prefijo: str, conservar: int) -> Path:
    """Crea `<carpeta>/<prefijo>_<AAAAMMDD_HHMMSS>.log` y registra también las excepciones no controladas."""
    carpeta.mkdir(parents=True, exist_ok=True)
    ruta = carpeta / f"{prefijo}_{dt.datetime.now():%Y%m%d_%H%M%S}{_EXTENSION}"
    manejador = logging.FileHandler(ruta, encoding="utf-8")
    manejador.setFormatter(
        logging.Formatter("%(asctime)s.%(msecs)03d %(levelname)-5s [%(name)s] %(message)s", datefmt="%Y-%m-%d %H:%M:%S")
    )
    LOGGER.handlers.clear()
    LOGGER.addHandler(manejador)
    LOGGER.setLevel(logging.INFO)
    LOGGER.propagate = False
    for borrado in depurar(carpeta, prefijo, conservar):
        LOGGER.info("borrado por antigüedad: %s", borrado)

    previo = sys.excepthook

    def registrar(tipo, valor, traza):
        LOGGER.error("excepción no controlada", exc_info=(tipo, valor, traza))
        previo(tipo, valor, traza)

    sys.excepthook = registrar
    return ruta


def info(mensaje: str, *args) -> None:
    LOGGER.info(mensaje, *args)


def aviso(mensaje: str, *args) -> None:
    LOGGER.warning(mensaje, *args)


def error(mensaje: str, *args, **kw) -> None:
    LOGGER.error(mensaje, *args, **kw)
