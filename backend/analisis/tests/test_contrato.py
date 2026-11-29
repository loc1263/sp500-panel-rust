# Prueba de compatibilidad entre lo que exporta el backend y lo que espera el frontend.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import re
import unittest
from pathlib import Path

import pandas as pd

from analisis import carteras, exportar

FRONTEND = Path(__file__).resolve().parents[3] / "frontend" / "src" / "lib"


def campos_de(interfaz: str) -> set[str]:
    """Nombres de los campos de `export interface <interfaz>` en tipos.ts."""
    texto = (FRONTEND / "tipos.ts").read_text(encoding="utf-8")
    cuerpo = re.search(rf"export interface {interfaz} \{{(.*?)\n\}}", texto, re.S)
    assert cuerpo, f"no se encontró la interfaz {interfaz} en tipos.ts"
    return set(re.findall(r"^\s{2}(\w+)\??:", cuerpo.group(1), re.M))


class ContratoTest(unittest.TestCase):
    def test_los_campos_de_cada_empresa_coinciden_con_el_frontend(self):
        exportados = set(exportar.CAMPOS_EMPRESA) | set(exportar.CAMPOS_RIESGO) | {"alertas"}
        self.assertEqual(exportados, campos_de("Empresa"))

    def test_los_campos_de_cada_trimestre_coinciden_con_el_frontend(self):
        self.assertEqual(set(exportar.CAMPOS_TRIMESTRE), campos_de("Trimestre"))

    def test_la_version_del_contrato_coincide_con_la_que_espera_el_frontend(self):
        texto = (FRONTEND / "datos.ts").read_text(encoding="utf-8")
        esperada = re.search(r"VERSION_ESPERADA = (\d+)", texto)
        self.assertIsNotNone(esperada)
        self.assertEqual(int(esperada.group(1)), exportar.VERSION_CONTRATO)


class ContratoCarterasTest(unittest.TestCase):
    """Los campos de cada objeto de carteras.json y carteras/<id>.json deben coincidir con los tipos del frontend."""

    @classmethod
    def setUpClass(cls):
        from analisis import datos as dt

        cfg = dt.leer_toml(dt.CONFIG_ANALISIS)
        empresas = pd.DataFrame({"Symbol": ["AAPL", "KO"], "Name": ["Apple Inc.", "Coca-Cola Company (The)"]})
        columnas = [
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
        ]

        def f(gestor, cik, periodo, emisor, valor, acciones):
            return [gestor, cik, periodo, "f", "a", emisor, "COM", emisor[:5], valor, acciones, "SH", None]

        filas = [
            f("A", 1, "2026-06-30", "APPLE INC", 60, 6),
            f("A", 1, "2026-06-30", "COCA COLA CO", 40, 4),
            f("A", 1, "2026-09-30", "APPLE INC", 80, 8),
            f("A", 1, "2026-09-30", "OTRA EMPRESA", 20, 2),
            f("B", 2, "2026-09-30", "APPLE INC", 50, 5),
        ]
        gestores = [{"cik": 1, "nombre": "A", "persona": "Pa"}, {"cik": 2, "nombre": "B", "persona": "Pb"}]
        cls.salida = carteras.construir(pd.DataFrame(filas, columns=columnas), empresas, pd.DataFrame(), cfg, gestores)

    def test_indice_de_carteras(self):
        idx = self.salida["carteras.json"]
        self.assertEqual(set(idx), campos_de("CarterasIndice"))
        self.assertEqual(set(idx["gestores"][0]), campos_de("GestorResumen"))
        self.assertEqual(set(idx["repetidas"][0]), campos_de("Consenso"))
        self.assertEqual(set(idx["repetidas"][0]["gestores"][0]), campos_de("GestorEnEmisor"))
        self.assertEqual(set(idx["compras"][0]), campos_de("Movimiento"))
        self.assertEqual(set(idx["por_ticker"]["AAPL"][0]), campos_de("GestorEnTicker"))

    def test_cartera_de_un_gestor(self):
        c = self.salida["carteras/1.json"]
        self.assertEqual(set(c), campos_de("Cartera"))
        periodo = c["periodos"][-1]
        self.assertEqual(set(periodo), campos_de("PeriodoCartera"))
        self.assertEqual(set(periodo["posiciones"][0]), campos_de("PosicionCartera"))
        self.assertEqual(set(periodo["vendidas"][0]), campos_de("PosicionVendida"))


if __name__ == "__main__":
    unittest.main()
