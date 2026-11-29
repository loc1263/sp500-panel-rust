# Pruebas de los cálculos de screening y riesgo con datos sintéticos.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import unittest

import numpy as np
import pandas as pd

from analisis import datos, riesgo, screening


def serie(valores, inicio="2021-01-01"):
    return pd.Series(valores, index=pd.bdate_range(inicio, periods=len(valores)), dtype=float)


class PercentilTest(unittest.TestCase):
    def test_percentil_dentro_del_sector(self):
        v = pd.Series([1.0, 2.0, 3.0, 10.0, 20.0, 30.0])
        sector = pd.Series(["A", "A", "A", "B", "B", "B"])
        p = screening.percentil(v, sector, min_sector=3)
        self.assertEqual(list(p.round(1)), [16.7, 50.0, 83.3, 16.7, 50.0, 83.3])

    def test_sector_pequeno_se_compara_con_todo_el_universo(self):
        v = pd.Series([1.0, 2.0, 3.0, 4.0])
        sector = pd.Series(["A", "A", "B", "B"])
        p = screening.percentil(v, sector, min_sector=5)
        self.assertEqual(list(p), [12.5, 37.5, 62.5, 87.5])

    def test_dato_ausente_no_recibe_percentil(self):
        v = pd.Series([1.0, np.nan, 3.0])
        p = screening.percentil(v, pd.Series(["A"] * 3), min_sector=2)
        self.assertTrue(np.isnan(p[1]))

    def test_menor_es_mejor_invierte_el_orden_y_los_negativos_no_cuentan(self):
        df = pd.DataFrame({"Sector": ["A"] * 4, "PE": [5.0, 10.0, 20.0, -3.0]})
        m = {"columna": "PE", "mayor_es_mejor": False, "solo_positivos": True}
        p = screening.percentil_metrica(df, m, min_sector=2)
        self.assertGreater(p[0], p[1])  # el P/E más bajo es el mejor
        self.assertGreater(p[1], p[2])
        self.assertTrue(np.isnan(p[3]))  # P/E negativo = sin dato

    def test_metrica_no_aplicable_al_sector(self):
        df = pd.DataFrame({"Sector": ["Financials", "Energy", "Energy"], "X": [1.0, 2.0, 3.0]})
        m = {"columna": "X", "mayor_es_mejor": True, "no_aplica": ["Financials"]}
        p = screening.percentil_metrica(df, m, min_sector=2)
        self.assertTrue(np.isnan(p[0]))


class RiesgoTest(unittest.TestCase):
    def test_caida_maxima(self):
        self.assertAlmostEqual(riesgo.caida_maxima(serie([100, 120, 60, 90])), -0.5)

    def test_cagr_de_un_anio(self):
        s = pd.Series([100.0, 110.0], index=pd.to_datetime(["2021-01-01", "2022-01-01"]))
        self.assertAlmostEqual(riesgo.cagr(s), 0.10, places=2)

    def test_beta_de_una_serie_que_duplica_al_mercado(self):
        rng = np.random.default_rng(0)
        m = pd.Series(rng.normal(0, 0.01, 200), index=pd.bdate_range("2021-01-01", periods=200))
        b, c = riesgo.beta(2 * m, m)
        self.assertAlmostEqual(b, 2.0)
        self.assertAlmostEqual(c, 1.0)

    def test_retorno_de_ventana(self):
        self.assertAlmostEqual(riesgo.retorno_ventana(serie([10, 11, 12, 15]), 2), 15 / 11 - 1)
        self.assertTrue(np.isnan(riesgo.retorno_ventana(serie([10, 11]), 5)))


class ReferenciaTest(unittest.TestCase):
    CFG = {
        "riesgo": {
            "indice": "^GSPC",
            "tasa_libre_modo": "irx",
            "tasa_libre_simbolo": "^IRX",
            "tasa_libre_fija": 0.0,
            "min_sesiones": 10,
        }
    }

    def datos(self, referencias):
        fechas = pd.bdate_range("2024-01-01", periods=30)
        precios = pd.DataFrame({"A": np.linspace(100, 130, 30), "B": np.linspace(50, 40, 30)}, index=fechas)
        return datos.Datos(None, None, None, precios, precios, referencias)

    def test_con_referencias_usa_el_indice_y_el_promedio_de_la_tasa(self):
        fechas = pd.bdate_range("2024-01-01", periods=30)
        ref = pd.DataFrame({"^GSPC": np.linspace(4000, 4400, 30), "^IRX": np.full(30, 4.0)}, index=fechas)
        r = riesgo.referencia(self.datos(ref), self.CFG)
        self.assertIn("S&P 500", r.nombre)
        self.assertAlmostEqual(r.tasa_libre, 0.04)
        self.assertAlmostEqual(r.indice.iloc[0], 100.0)
        self.assertAlmostEqual(r.mercado.iloc[1], 4400 / 4000 / 1 * 0 + (np.linspace(4000, 4400, 30)[1] / 4000 - 1))

    def test_sin_referencias_usa_el_promedio_del_universo_y_la_tasa_fija(self):
        r = riesgo.referencia(self.datos(pd.DataFrame()), self.CFG)
        self.assertIn("promedio simple", r.nombre)
        self.assertEqual(r.tasa_libre, 0.0)
        self.assertIn("fija", r.fuente_tasa)


class DerivadasTest(unittest.TestCase):
    def test_crecimiento_de_12_meses_exige_el_mismo_periodo_un_anio_antes(self):
        fechas = pd.to_datetime(["2023-03-31", "2023-06-30", "2023-09-30", "2023-12-31", "2024-03-31"])
        ind = pd.DataFrame(
            {
                "Symbol": "X",
                "PeriodEnd": fechas,
                "Revenue_TTM": [100.0, 105.0, 110.0, 120.0, 150.0],
                "OperatingIncome_TTM": [10.0, 10.0, 10.0, 10.0, 15.0],
                "NetIncome_TTM": [10.0, 10.0, 10.0, 10.0, 20.0],
                "NetIncome_Q": [1.0] * 5,
                "OperatingIncome_Q": [2.0] * 5,
                "Revenue_Q": [20.0] * 5,
            }
        )
        cfg = {"screening": {"trimestres_estabilidad": 4, "min_trimestres_estabilidad": 3}}
        r = datos.agregar_derivadas(ind, cfg)
        self.assertTrue(r["Crec_Ingresos_TTM"].iloc[:4].isna().all())
        self.assertAlmostEqual(r["Crec_Ingresos_TTM"].iloc[4], 0.5)
        self.assertAlmostEqual(r["Estab_MargenOp"].iloc[-1], 0.0)
        self.assertAlmostEqual(r["Crec_Utilidad_TTM"].iloc[4], 1.0)
        self.assertAlmostEqual(r["Estab_MargenNeto"].iloc[-1], 0.0)


if __name__ == "__main__":
    unittest.main()
