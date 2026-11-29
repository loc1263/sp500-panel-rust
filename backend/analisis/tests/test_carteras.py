# Pruebas del análisis de carteras (13F): emparejamiento por nombre, cambios entre trimestres y consenso.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import json
import unittest

import pandas as pd

from analisis import carteras
from analisis import datos as dt

CFG = dt.leer_toml(dt.CONFIG_ANALISIS)
EMPRESAS = pd.DataFrame(
    {
        "Symbol": ["AAPL", "GOOGL", "GOOG", "KO", "UBER", "TTWO", "LYV", "TGT"],
        "Name": [
            "Apple Inc.",
            "Alphabet Inc. (Class A)",
            "Alphabet Inc. (Class C)",
            "Coca-Cola Company (The)",
            "Uber",
            "Take-Two Interactive",
            "Live Nation Entertainment",
            "Target",
        ],
    }
)


class NombresTest(unittest.TestCase):
    def test_normaliza_abreviaturas_sufijos_y_puntuacion(self):
        self.assertEqual(carteras.normalizar("COCA COLA CO", CFG), carteras.normalizar("Coca-Cola Company (The)", CFG))
        self.assertEqual(carteras.normalizar("BANK OF AMER CORP", CFG), "BANK OF AMERICA")
        self.assertEqual(carteras.normalizar("ELEVANCE HEALTH INC FORMERLY ANTHEM", CFG), "ELEVANCE HEALTH")

    def test_empareja_con_el_sp500_y_las_clases_de_alphabet_comparten_simbolo(self):
        mapa = carteras.construir_mapa(EMPRESAS, CFG)
        self.assertEqual(carteras.emparejar("APPLE INC", mapa, CFG), "AAPL")
        self.assertEqual(carteras.emparejar("ALPHABET INC", mapa, CFG), "GOOGL")
        self.assertEqual(carteras.emparejar("UBER TECHNOLOGIES INC", mapa, CFG), "UBER")

    def test_acepta_nombres_cortados_por_el_ancho_del_formulario(self):
        mapa = carteras.construir_mapa(EMPRESAS, CFG)
        self.assertEqual(carteras.emparejar("TAKE-TWO INTERACTIVE SOFTWAR", mapa, CFG), "TTWO")
        self.assertEqual(carteras.emparejar("LIVE NATION ENTERTAINMENT IN", mapa, CFG), "LYV")

    def test_no_empareja_empresas_distintas_con_un_nombre_parecido(self):
        mapa = carteras.construir_mapa(EMPRESAS, CFG)
        self.assertIsNone(carteras.emparejar("TARGET HOSPITALITY CORP", mapa, CFG))
        self.assertIsNone(carteras.emparejar("SIRIUSXM HOLDINGS INC", mapa, CFG))


def posiciones(filas):
    return pd.DataFrame(
        filas,
        columns=[
            "Manager",
            "CIK",
            "Period",
            "Filed",
            "Accession",
            "Issuer",
            "Class",
            "CUSIP",
            "Value",
            "Shares",
            "ShareType",
            "PutCall",
        ],
    )


class CambiosTest(unittest.TestCase):
    def agregado(self, filas):
        mapa = carteras.construir_mapa(EMPRESAS, CFG)
        nombres = dict(zip(EMPRESAS["Symbol"], EMPRESAS["Name"], strict=True))
        return carteras.agregar_emisores(posiciones(filas), mapa, nombres, CFG)

    def fila(self, emisor, valor, acciones, clase="COM", opcion=None, cusip="X"):
        return ["G", 1, "2026-06-30", "f", "a", emisor, clase, cusip, valor, acciones, "SH", opcion]

    def test_une_las_clases_y_excluye_las_opciones(self):
        df = self.agregado(
            [
                self.fila("ALPHABET INC", 100, 10, "CAP STK CL A", cusip="A"),
                self.fila("ALPHABET INC", 50, 5, "CAP STK CL C", cusip="C"),
                self.fila("APPLE INC", 70, 7),
                self.fila("APPLE INC", 999, 99, opcion="Put"),
            ]
        )
        self.assertEqual(list(df["ticker"]), ["GOOGL", "AAPL"])
        self.assertEqual(list(df["valor"]), [150.0, 70.0])
        self.assertEqual(list(df["acciones"]), [15.0, 7.0])

    def test_clasifica_nuevas_aumentadas_reducidas_vendidas_y_respeta_los_splits(self):
        antes = self.agregado(
            [
                self.fila("APPLE INC", 100, 100),
                self.fila("COCA COLA CO", 50, 50),
                self.fila("UBER TECHNOLOGIES INC", 10, 10),
                self.fila("ESTADOS UNIDOS SA", 5, 5),
            ]
        )
        ahora = self.agregado(
            [
                self.fila("APPLE INC", 100, 400),
                self.fila("COCA COLA CO", 80, 80),
                self.fila("UBER TECHNOLOGIES INC", 4, 4),
                self.fila("TARGET", 9, 9),
            ]
        )
        splits = pd.DataFrame(
            {"Symbol": ["AAPL"], "Date": [pd.Timestamp("2026-08-01")], "Numerator": [4.0], "Denominator": [1.0]}
        )
        estados, vendidas = carteras.cambios(
            antes, ahora, splits, pd.Timestamp("2026-03-31"), pd.Timestamp("2026-06-30"), 0.01
        )
        self.assertEqual(estados["AAPL"]["estado"], "aumentada")  # el split fuera del intervalo no cuenta
        splits["Date"] = pd.Timestamp("2026-05-01")
        estados, vendidas = carteras.cambios(
            antes, ahora, splits, pd.Timestamp("2026-03-31"), pd.Timestamp("2026-06-30"), 0.01
        )
        self.assertEqual(estados["AAPL"]["estado"], "igual")  # 100 acciones antes del split 4:1 = 400 ahora
        self.assertEqual(estados["KO"]["estado"], "aumentada")
        self.assertEqual(estados["UBER"]["estado"], "reducida")
        self.assertEqual(estados["TGT"]["estado"], "nueva")
        self.assertEqual([v["emisor"] for v in vendidas], ["Estados Unidos SA"])


class SlugTest(unittest.TestCase):
    def test_slug(self):
        self.assertEqual(carteras.slug("Warren Buffett"), "warren-buffett")
        self.assertEqual(carteras.slug(" Li  Lu "), "li-lu")


class ConstruirTest(unittest.TestCase):
    def test_estructura_pesos_y_consenso_sin_gestores_desactualizados(self):
        def f(gestor, cik, periodo, emisor, valor, acciones):
            return [gestor, cik, periodo, "f", "a", emisor, "COM", emisor[:5], valor, acciones, "SH", None]

        filas = [
            f("A", 1, "2026-06-30", "APPLE INC", 60, 6),
            f("A", 1, "2026-06-30", "COCA COLA CO", 40, 4),
            f("A", 1, "2026-09-30", "APPLE INC", 80, 8),
            f("A", 1, "2026-09-30", "COCA COLA CO", 20, 2),
            f("B", 2, "2026-09-30", "APPLE INC", 50, 5),
            f("C", 3, "2024-03-31", "APPLE INC", 90, 9),  # último 13F muy antiguo
        ]
        gestores = [
            {"cik": 1, "nombre": "A", "persona": "Pa"},
            {"cik": 2, "nombre": "B", "persona": "Pb"},
            {"cik": 3, "nombre": "C", "persona": "Pc"},
        ]
        salida = carteras.construir(posiciones(filas), EMPRESAS, pd.DataFrame(), CFG, gestores)
        json.dumps(salida, allow_nan=False)  # todo serializable
        a = salida["carteras/1.json"]["periodos"][-1]
        self.assertAlmostEqual(sum(p["peso"] for p in a["posiciones"]), 1.0, places=5)
        self.assertEqual(a["posiciones"][0]["ticker"], "AAPL")
        self.assertEqual(a["posiciones"][0]["estado"], "aumentada")
        self.assertEqual(a["posiciones"][1]["estado"], "reducida")
        resumen = {g["id"]: g for g in salida["carteras.json"]["gestores"]}
        self.assertTrue(resumen["1"]["vigente"] and not resumen["3"]["vigente"])
        repetidas = salida["carteras.json"]["repetidas"]
        self.assertEqual([(r["ticker"], r["n_gestores"]) for r in repetidas], [("AAPL", 2)])  # C no cuenta
        self.assertEqual({g["slug"] for g in salida["carteras.json"]["por_ticker"]["AAPL"]}, {"pa", "pb"})


if __name__ == "__main__":
    unittest.main()
