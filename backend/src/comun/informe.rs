// Resultado de una etapa del pipeline.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::time::Duration;

pub struct Informe {
    pub etapa: &'static str,
    pub procesados: usize,
    pub fallidos: Vec<String>,
    // Líneas informativas para el reporte final (archivos escritos, conteos).
    pub detalle: Vec<String>,
    // Situaciones a revisar que no son fallos (símbolos omitidos).
    pub avisos: Vec<String>,
    pub duracion: Duration,
}
