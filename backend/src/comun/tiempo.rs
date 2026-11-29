// Formato de duraciones para los mensajes de cada etapa.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::time::Duration;

pub fn formato(d: Duration) -> String {
    let seg = d.as_secs_f64();
    format!("{}m {:.1}s", (seg / 60.0) as u64, seg % 60.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatea_minutos_y_segundos() {
        assert_eq!(formato(Duration::from_millis(63_700)), "1m 3.7s");
        assert_eq!(formato(Duration::from_secs(5)), "0m 5.0s");
    }
}
