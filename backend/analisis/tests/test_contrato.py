# Prueba de compatibilidad entre lo que exporta el backend y lo que espera el frontend.
# Autor: Luis Oyanader C + Claude
# Fecha: 2026-11-29

import re
import unittest
from pathlib import Path

from analisis import exportar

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


if __name__ == "__main__":
    unittest.main()
