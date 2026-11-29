// Lista de símbolos del S&P 500.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use reqwest::blocking::Client;
use serde::Deserialize;

use crate::comun::opciones::Opciones;
use crate::config::Config;
use crate::Resultado;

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

// Símbolos a procesar: los indicados por línea de comandos o, si no, el S&P 500; con `--limite` se recorta.
pub fn lista(cfg: &Config, opciones: &Opciones) -> Resultado<Vec<String>> {
    let mut simbolos = match &opciones.simbolos {
        Some(s) => s.clone(),
        None => obtener_simbolos(&Client::new(), &cfg.general.url_constituyentes)?,
    };
    if let Some(n) = opciones.limite {
        simbolos.truncate(n);
    }
    Ok(simbolos)
}
