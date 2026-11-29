# Pruebas de la salida por consola y del registro de los análisis.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import io
import sys
import unittest

from analisis import consola as cs
from analisis import registro

RETORNO_DE_CARRO = chr(13)
BORRAR_LINEA = chr(27) + "[K"


class Terminal(io.StringIO):
    def isatty(self):
        return True


class FormatoTest(unittest.TestCase):
    def test_separador_de_miles(self):
        self.assertEqual(cs.miles(0), "0")
        self.assertEqual(cs.miles(999), "999")
        self.assertEqual(cs.miles(623485), "623.485")
        self.assertEqual(cs.miles(4120793), "4.120.793")

    def test_duracion(self):
        self.assertEqual(cs.duracion(63.7), "1m 3.7s")
        self.assertEqual(cs.duracion(5), "0m 5.0s")

    def test_la_caja_mantiene_el_ancho(self):
        for linea in cs.caja(["uno", "", "otra línea más larga"]).splitlines():
            self.assertEqual(len(linea), cs.ANCHO + 2, linea)


class RegistroTest(unittest.TestCase):
    def test_se_conservan_los_logs_mas_recientes_del_mismo_prefijo(self):
        nombres = [
            "analisis_20261129_101556.log",
            "analisis_20261127_090000.log",
            "analisis_20261126_080000.log",
            "sp500_20200101_000000.log",
            "analisis_notas.txt",
        ]
        self.assertEqual(registro.a_borrar(nombres, "analisis", 2), ["analisis_20261126_080000.log"])
        self.assertEqual(registro.a_borrar(nombres, "analisis", 3), [])
        self.assertEqual(registro.a_borrar(nombres, "analisis", 0), [])


class PasoTest(unittest.TestCase):
    def test_en_terminal_se_dibuja_el_avance_y_se_sobrescribe_la_linea(self):
        original = sys.stdout
        sys.stdout = Terminal()
        try:
            con = cs.Consola()
            with con.paso("calculando") as p:
                for i in range(1, 11):
                    p.progreso(i, 10)
            salida = sys.stdout.getvalue()
        finally:
            sys.stdout = original
        self.assertIn(RETORNO_DE_CARRO, salida)  # la línea de avance se reescribe
        self.assertIn("█", salida)
        self.assertIn("100%", salida)
        self.assertIn(BORRAR_LINEA, salida)  # la línea final borra la de avance

    def test_un_paso_con_error_se_marca_y_la_excepcion_se_propaga(self):
        con = cs.Consola()
        with self.assertRaises(ValueError):
            with con.paso("falla"):
                raise ValueError("dato inválido")
        self.assertFalse(con.resultados[0].correcto)
        self.assertIn("dato inválido", con.resultados[0].avisos[0])

    def test_un_paso_correcto_guarda_detalle_y_avisos(self):
        con = cs.Consola()
        with con.paso("bien") as p:
            p.detalle("3 filas")
            p.aviso("revisar X")
        r = con.resultados[0]
        self.assertTrue(r.correcto)
        self.assertEqual((r.detalle, r.avisos), (["3 filas"], ["revisar X"]))


if __name__ == "__main__":
    unittest.main()
