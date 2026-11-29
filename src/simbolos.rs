// Lista de símbolos del S&P 500.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use reqwest::blocking::Client;
use serde::Deserialize;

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
