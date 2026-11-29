// Formato de duraciones para los mensajes de cada etapa.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::time::Duration;

pub fn formato(d: Duration) -> String {
    let seg = d.as_secs_f64();
    format!("{}m {:.1}s", (seg / 60.0) as u64, seg % 60.0)
}
