# Salida por consola de los análisis: banner, pasos con progreso y tiempo, y reporte final.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import os
import sys
import time
from contextlib import contextmanager
from dataclasses import dataclass, field

from . import registro

ANCHO = 66
MAX_AVISOS_VISIBLES = 8
_LIMITE_LINEA = 110
ANCHO_NOMBRE = 32


def miles(n: int) -> str:
    """Separador de miles con punto: 623485 -> '623.485'."""
    return f"{n:,}".replace(",", ".")


def duracion(segundos: float) -> str:
    return f"{int(segundos // 60)}m {segundos % 60:.1f}s"


def _recortar(texto: str) -> str:
    return texto if len(texto) <= _LIMITE_LINEA else texto[:_LIMITE_LINEA] + "…"


def caja(lineas: list[str]) -> str:
    borde = "─" * ANCHO
    cuerpo = "\n".join(f"│  {linea}{' ' * max(ANCHO - len(linea) - 2, 0)}│" for linea in lineas)
    return f"╭{borde}╮\n{cuerpo}\n╰{borde}╯"


@dataclass
class Resultado:
    nombre: str
    segundos: float = 0.0
    correcto: bool = True
    detalle: list[str] = field(default_factory=list)
    avisos: list[str] = field(default_factory=list)


class Paso:
    def __init__(self, consola: "Consola", resultado: Resultado):
        self._c = consola
        self.r = resultado

    def detalle(self, texto: str) -> None:
        self.r.detalle.append(texto)
        registro.info("%s: %s", self.r.nombre, texto)

    def aviso(self, texto: str) -> None:
        self.r.avisos.append(texto)
        registro.aviso("%s: %s", self.r.nombre, texto)

    def progreso(self, hecho: int, total: int) -> None:
        self._c._progreso(self.r.nombre, hecho, total)


class Consola:
    def __init__(self):
        # La consola de Windows usa cp1252 por defecto y no puede mostrar ▸/✔/✖.
        if hasattr(sys.stdout, "reconfigure"):
            sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        self.tty = sys.stdout.isatty()
        self.color = self.tty and "NO_COLOR" not in os.environ
        if self.color and os.name == "nt":
            os.system("")  # activa los códigos ANSI en la consola de Windows
        self.resultados: list[Resultado] = []
        self._inicio = time.perf_counter()
        self._ultimo_pct = -1

    def _c(self, codigo: str, texto: str) -> str:
        return f"\033[{codigo}m{texto}\033[0m" if self.color else texto

    def banner(self, titulo: str, lineas: list[str]) -> None:
        print()
        print(caja([titulo, "", *lineas]))
        print()

    def _progreso(self, nombre: str, hecho: int, total: int) -> None:
        # Sin terminal (redirección a archivo) no se dibuja el avance.
        if not self.tty or total <= 0:
            return
        pct = int(hecho * 100 / total)
        if pct != self._ultimo_pct:
            self._ultimo_pct = pct
            relleno = int(pct / 100 * 28)
            sys.stdout.write(
                f"\r▸ {nombre:<{ANCHO_NOMBRE - 2}} {'█' * relleno}{'░' * (28 - relleno)} {hecho}/{total} {pct:>3}%"
            )
            sys.stdout.flush()

    @contextmanager
    def paso(self, nombre: str):
        resultado = Resultado(nombre)
        registro.info("%s: iniciando", nombre)
        if self.tty:
            sys.stdout.write(f"\r▸ {nombre}…")
            sys.stdout.flush()
        else:
            print(f"▸ {nombre}: iniciando")
        self._ultimo_pct = -1
        t0 = time.perf_counter()
        try:
            yield Paso(self, resultado)
        except Exception as e:
            resultado.segundos = time.perf_counter() - t0
            resultado.correcto = False
            resultado.avisos.append(f"{type(e).__name__}: {e}")
            registro.error("%s: falló", nombre, exc_info=True)
            self._linea_final(resultado)
            self.resultados.append(resultado)
            raise
        resultado.segundos = time.perf_counter() - t0
        registro.info("%s: terminado en %s", nombre, duracion(resultado.segundos))
        self._linea_final(resultado)
        self.resultados.append(resultado)

    def _linea_final(self, r: Resultado) -> None:
        marca = self._c("32", "✔") if r.correcto else self._c("31", "✖")
        texto = f"{marca} {r.nombre:<{ANCHO_NOMBRE}}{r.segundos:>6.1f}s"
        # En terminal se sobrescribe la línea de avance (\r + borrado hasta el final).
        print(f"\r\033[K{texto}" if self.tty else texto)

    def reporte(self, error: str | None, log: str | None) -> None:
        linea = "─" * (ANCHO + 2)
        print(f"\n{self._c('1', 'RESULTADOS')}")
        print(linea)
        for r in self.resultados:
            marca = self._c("31", "✖") if not r.correcto else self._c("33", "⚠") if r.avisos else self._c("32", "✔")
            print(f" {marca} {r.nombre:<{ANCHO_NOMBRE}}{duracion(r.segundos):>9}")
            for d in r.detalle:
                print(f"     {self._c('2', _recortar(d))}")
            visibles = r.avisos[:MAX_AVISOS_VISIBLES]
            for a in visibles:
                print(f"     {self._c('33', '⚠')} {_recortar(a)}")
            if len(r.avisos) > len(visibles):
                print(f"     … y {len(r.avisos) - len(visibles)} más (ver el log)")
        print(linea)
        print(f" Tiempo total  {self._c('1', duracion(time.perf_counter() - self._inicio))}")
        if log:
            print(f" Log           {log}")
        if error:
            print(f"\n {self._c('31;1', '✖ Análisis detenido:')} {error}")
        print()
