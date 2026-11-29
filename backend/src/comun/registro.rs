// Registro (log) de cada corrida en un archivo con fecha y hora, para revisar errores y comportamientos.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::fmt::Display;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use chrono::Local;

use crate::Resultado;

struct Registro {
    archivo: Mutex<File>,
    ruta: PathBuf,
}

static REGISTRO: OnceLock<Registro> = OnceLock::new();

#[derive(Clone, Copy)]
enum Nivel {
    Info,
    Aviso,
    Error,
}

impl Nivel {
    fn etiqueta(self) -> &'static str {
        match self {
            Nivel::Info => "INFO ",
            Nivel::Aviso => "WARN ",
            Nivel::Error => "ERROR",
        }
    }
}

fn nombre_archivo(prefijo: &str, marca: &str, parcial: bool) -> String {
    let sufijo = if parcial { "_parcial" } else { "" };
    format!("{prefijo}_{marca}{sufijo}.log")
}

fn formatear(momento: &str, nivel: Nivel, etapa: &str, mensaje: &str) -> String {
    format!("{momento} {} [{etapa}] {mensaje}\n", nivel.etiqueta())
}

// Crea `<carpeta>/<prefijo>_<AAAAMMDD_HHMMSS>[_parcial].log` y registra también los pánicos.
pub fn iniciar(carpeta: &str, prefijo: &str, parcial: bool, conservar: usize) -> Resultado<PathBuf> {
    fs::create_dir_all(carpeta).map_err(|e| format!("no se pudo crear la carpeta {carpeta}: {e}"))?;
    let marca = Local::now().format("%Y%m%d_%H%M%S").to_string();
    let ruta = PathBuf::from(carpeta).join(nombre_archivo(prefijo, &marca, parcial));
    let archivo = File::create(&ruta).map_err(|e| format!("no se pudo crear {}: {e}", ruta.display()))?;
    REGISTRO
        .set(Registro {
            archivo: Mutex::new(archivo),
            ruta: ruta.clone(),
        })
        .map_err(|_| "el registro ya estaba iniciado")?;

    for borrado in depurar(carpeta, prefijo, conservar) {
        info("log", format!("borrado por antigüedad: {borrado}"));
    }

    let previo = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        error("panic", info);
        previo(info);
    }));
    Ok(ruta)
}

// De los nombres de log (`<prefijo>_<fecha>_<hora>[_parcial].log`), los que sobran para conservar los más recientes.
// El orden alfabético es el cronológico porque la fecha va en el nombre.
fn a_borrar(mut nombres: Vec<String>, prefijo: &str, conservar: usize) -> Vec<String> {
    let inicio = format!("{prefijo}_");
    nombres.retain(|n| n.starts_with(&inicio) && n.ends_with(".log"));
    nombres.sort();
    if conservar == 0 || nombres.len() <= conservar {
        return Vec::new();
    }
    nombres.truncate(nombres.len() - conservar);
    nombres
}

// Borra los logs más antiguos de la carpeta; devuelve los nombres borrados. Los fallos se ignoran: no deben detener la corrida.
fn depurar(carpeta: &str, prefijo: &str, conservar: usize) -> Vec<String> {
    let Ok(entradas) = fs::read_dir(carpeta) else {
        return Vec::new();
    };
    let nombres: Vec<String> = entradas
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    a_borrar(nombres, prefijo, conservar)
        .into_iter()
        .filter(|n| fs::remove_file(PathBuf::from(carpeta).join(n)).is_ok())
        .collect()
}

pub fn ruta() -> Option<PathBuf> {
    REGISTRO.get().map(|r| r.ruta.clone())
}

fn escribir(nivel: Nivel, etapa: &str, mensaje: impl Display) {
    let Some(r) = REGISTRO.get() else { return };
    let momento = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
    // Un mensaje por línea: los saltos internos se aplanan para poder filtrar el archivo con grep.
    let texto = mensaje.to_string().replace('\n', " | ");
    if let Ok(mut f) = r.archivo.lock() {
        let _ = f.write_all(formatear(&momento, nivel, etapa, &texto).as_bytes());
    }
}

pub fn info(etapa: &str, mensaje: impl Display) {
    escribir(Nivel::Info, etapa, mensaje);
}

pub fn aviso(etapa: &str, mensaje: impl Display) {
    escribir(Nivel::Aviso, etapa, mensaje);
}

pub fn error(etapa: &str, mensaje: impl Display) {
    escribir(Nivel::Error, etapa, mensaje);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombre_del_archivo_segun_el_modo() {
        assert_eq!(
            nombre_archivo("sp500", "20261129_101502", false),
            "sp500_20261129_101502.log"
        );
        assert_eq!(
            nombre_archivo("sp500", "20261129_101502", true),
            "sp500_20261129_101502_parcial.log"
        );
    }

    #[test]
    fn linea_con_fecha_nivel_y_etapa() {
        let l = formatear("2026-11-29 10:15:02.123", Nivel::Error, "sec", "falló AAPL");
        assert_eq!(l, "2026-11-29 10:15:02.123 ERROR [sec] falló AAPL\n");
        assert!(formatear("t", Nivel::Aviso, "x", "m").contains("WARN "));
    }

    #[test]
    fn se_conservan_los_logs_mas_recientes() {
        let nombres: Vec<String> = [
            "sp500_20261129_101556.log",
            "sp500_20261127_090000.log",
            "sp500_20261128_120000_parcial.log",
            "sp500_20261126_080000.log",
            "otro_20200101_000000.log",
            "sp500_notas.txt",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            a_borrar(nombres.clone(), "sp500", 2),
            ["sp500_20261126_080000.log", "sp500_20261127_090000.log"]
        );
        assert!(a_borrar(nombres.clone(), "sp500", 4).is_empty());
        assert!(a_borrar(nombres, "sp500", 0).is_empty());
    }

    #[test]
    fn sin_iniciar_no_hace_nada() {
        info("prueba", "no debe fallar sin registro");
    }
}
