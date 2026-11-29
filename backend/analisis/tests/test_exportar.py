# Pruebas de la exportación a JSON: tipos serializables y ausencia de NaN.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import json
import unittest

import numpy as np
import pandas as pd

from analisis import exportar


class ValorTest(unittest.TestCase):
    def test_los_datos_ausentes_o_no_finitos_pasan_a_null(self):
        for x in [None, np.nan, float("inf"), -np.inf, pd.NA, pd.NaT]:
            self.assertIsNone(exportar.valor(x), repr(x))

    def test_tipos_de_numpy_y_fechas(self):
        self.assertEqual(exportar.valor(np.int64(3)), 3)
        self.assertIsInstance(exportar.valor(np.int64(3)), int)
        self.assertEqual(exportar.valor(np.float64(1.23456789), 3), 1.235)
        self.assertEqual(exportar.valor(pd.Timestamp("2026-11-27")), "2026-11-27")
        self.assertEqual(exportar.valor("ok"), "ok")

    def test_el_resultado_es_json_estricto(self):
        fila = {"a": exportar.valor(np.nan), "b": exportar.valor(np.float64(2.5)), "c": exportar.valor(pd.NaT)}
        self.assertEqual(json.loads(json.dumps(fila, allow_nan=False)), {"a": None, "b": 2.5, "c": None})


class AlinearTest(unittest.TestCase):
    def test_alinea_con_las_fechas_globales_y_deja_null_donde_falta(self):
        fechas = pd.to_datetime(["2026-01-01", "2026-01-02", "2026-01-03"])
        s = pd.Series([10.0, 12.5], index=pd.to_datetime(["2026-01-02", "2026-01-03"]))
        self.assertEqual(exportar.alinear(s, fechas), [None, 10.0, 12.5])


class EmpresaTest(unittest.TestCase):
    def test_una_fila_con_nan_se_exporta_como_json_valido(self):
        fila = pd.Series({col: np.nan for col in exportar.CAMPOS_EMPRESA.values()}, dtype=object)
        fila["Symbol"], fila["Name"], fila["Sector"] = "XYZ", "Ejemplo", "Energy"
        fila["Alertas"] = "ROE > 100% · acciones s/verificar"
        d = exportar.empresa(fila, None)
        self.assertEqual(d["alertas"], ["ROE > 100%", "acciones s/verificar"])
        self.assertIsNone(d["pe"])
        self.assertIsNone(d["cagr"])
        json.dumps(d, allow_nan=False)

    def test_sin_alertas_la_lista_queda_vacia(self):
        fila = pd.Series({col: np.nan for col in exportar.CAMPOS_EMPRESA.values()}, dtype=object)
        fila["Alertas"] = ""
        self.assertEqual(exportar.empresa(fila, None)["alertas"], [])


if __name__ == "__main__":
    unittest.main()
