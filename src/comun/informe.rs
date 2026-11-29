// Resultado de una etapa del pipeline.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::time::Duration;

pub struct Informe {
    pub etapa: &'static str,
    pub procesados: usize,
    pub fallidos: Vec<String>,
    pub duracion: Duration,
}
