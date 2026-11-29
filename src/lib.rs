// Código compartido entre los binarios: configuración, lista de símbolos y tipo de resultado.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::error::Error;
use std::fs;
use std::path::PathBuf;

use reqwest::blocking::Client;
use serde::Deserialize;

pub type Resultado<T> = Result<T, Box<dyn Error + Send + Sync>>;

// Ubicación por defecto del archivo de configuración; se cambia con --config.
const CONFIG_POR_DEFECTO: &str = "config.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub general: General,
    pub precios: Precios,
    pub sec: Sec,
    pub fundamentales: Fundamentales,
    pub indicadores: Indicadores,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct General {
    pub url_constituyentes: String,
    pub formato_fecha: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Precios {
    pub user_agent: String,
    pub url_chart: String,
    pub rango: String,
    pub intervalo: String,
    pub hilos: usize,
    pub reintentos: u32,
    pub espera_reintento_ms: u64,
    pub timeout_s: u64,
    pub decimales: usize,
    pub salida: String,
    pub salida_splits: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sec {
    pub user_agent: String,
    pub url_tickers: String,
    pub url_companyfacts: String,
    pub formularios: Vec<String>,
    pub anios: u32,
    pub hilos: usize,
    pub reintentos: u32,
    pub intervalo_ms: u64,
    pub espera_reintento_ms: u64,
    pub timeout_s: u64,
    pub salida: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Indicadores {
    pub salida: String,
    pub salida_valoracion: String,
    pub decimales: usize,
    pub dias_anio: i64,
    pub tolerancia_dias: i64,
    pub tolerancia_acciones: f64,
    pub dias_bolsa_anio: usize,
    pub horizontes_meses: Vec<u32>,
    pub posiciones: Vec<Posicion>,
}

// Ubicación de cada trimestre fiscal respecto del cierre del año fiscal.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Posicion {
    pub periodo: String,
    pub dias_antes: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fundamentales {
    pub salida: String,
    pub periodos: Vec<Periodo>,
    pub metricas: Vec<Metrica>,
}

// Un período se identifica por la duración en días de los hechos de flujo.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Periodo {
    pub nombre: String,
    pub min_dias: i64,
    pub max_dias: i64,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    // Acumulado en un lapso (estado de resultados, flujo de caja).
    Flujo,
    // Valor en una fecha (balance).
    Saldo,
}

// Los conceptos se prueban en orden y se usa el primero que tenga dato para cada período.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metrica {
    pub nombre: String,
    pub tipo: Tipo,
    pub taxonomia: String,
    pub unidad: String,
    pub conceptos: Vec<String>,
}

// Lee la configuración y devuelve además los argumentos restantes (sin --config).
pub fn cargar_config() -> Resultado<(Config, Vec<String>)> {
    let mut ruta = PathBuf::from(CONFIG_POR_DEFECTO);
    let mut resto = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if a == "--config" {
            ruta = args.next().ok_or("falta el valor de --config")?.into();
        } else {
            resto.push(a);
        }
    }
    let texto = fs::read_to_string(&ruta)
        .map_err(|e| format!("no se pudo leer {}: {e}", ruta.display()))?;
    let config = toml::from_str(&texto)
        .map_err(|e| format!("configuración inválida en {}: {e}", ruta.display()))?;
    Ok((config, resto))
}

#[derive(Deserialize)]
struct Constituyente {
    #[serde(rename = "Symbol")]
    simbolo: String,
}

pub fn obtener_simbolos(cliente: &Client, url: &str) -> Resultado<Vec<String>> {
    let texto = cliente.get(url).send()?.error_for_status()?.text()?;
    let mut lector = csv::Reader::from_reader(texto.as_bytes());
    let mut simbolos = Vec::new();
    for fila in lector.deserialize::<Constituyente>() {
        simbolos.push(fila?.simbolo);
    }
    Ok(simbolos)
}
