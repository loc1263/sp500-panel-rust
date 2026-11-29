// Empresas del S&P 500: símbolo, nombre y clasificación sectorial.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use reqwest::blocking::Client;
use serde::Deserialize;

use crate::Resultado;
use crate::comun::opciones::Opciones;
use crate::comun::salida::Atomico;
use crate::config::Config;

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Empresa {
    #[serde(rename = "Symbol")]
    pub simbolo: String,
    #[serde(rename = "Security")]
    pub nombre: String,
    #[serde(rename = "GICS Sector")]
    pub sector: String,
    #[serde(rename = "GICS Sub-Industry")]
    pub subindustria: String,
}

fn leer_empresas(csv_texto: &str) -> Resultado<Vec<Empresa>> {
    let mut lector = csv::Reader::from_reader(csv_texto.as_bytes());
    let mut empresas = Vec::new();
    for fila in lector.deserialize::<Empresa>() {
        empresas.push(fila?);
    }
    Ok(empresas)
}

pub fn obtener_empresas(cliente: &Client, url: &str) -> Resultado<Vec<Empresa>> {
    leer_empresas(&cliente.get(url).send()?.error_for_status()?.text()?)
}

// Empresas a procesar: las indicadas por línea de comandos (en ese orden) o, si no, el S&P 500;
// con `--limite` se recorta. Un símbolo pedido que no está en el índice se conserva sin clasificación.
pub fn empresas(cfg: &Config, opciones: &Opciones) -> Resultado<Vec<Empresa>> {
    let todas = obtener_empresas(&Client::new(), &cfg.general.url_constituyentes)?;
    let mut elegidas = match &opciones.simbolos {
        Some(pedidos) => pedidos
            .iter()
            .map(|s| {
                todas
                    .iter()
                    .find(|e| &e.simbolo == s)
                    .cloned()
                    .unwrap_or_else(|| Empresa {
                        simbolo: s.clone(),
                        nombre: String::new(),
                        sector: String::new(),
                        subindustria: String::new(),
                    })
            })
            .collect(),
        None => todas,
    };
    if let Some(n) = opciones.limite {
        elegidas.truncate(n);
    }
    Ok(elegidas)
}

pub fn lista(cfg: &Config, opciones: &Opciones) -> Resultado<Vec<String>> {
    Ok(empresas(cfg, opciones)?.into_iter().map(|e| e.simbolo).collect())
}

pub fn guardar(empresas: &[Empresa], ruta: &str) -> Resultado<()> {
    let mut escritor = csv::Writer::from_writer(Atomico::crear(ruta)?);
    escritor.write_record(["Symbol", "Name", "Sector", "SubIndustry"])?;
    for e in empresas {
        escritor.write_record([&e.simbolo, &e.nombre, &e.sector, &e.subindustria])?;
    }
    escritor
        .into_inner()
        .map_err(|e| format!("no se pudo escribir {ruta}: {e}"))?
        .cerrar()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_nombre_y_sector_aunque_haya_comas_en_otras_columnas() {
        let csv = "Symbol,Security,GICS Sector,GICS Sub-Industry,Headquarters Location,Date added,CIK,Founded\n\
                   MMM,3M,Industrials,Industrial Conglomerates,\"Saint Paul, Minnesota\",1957-03-04,66740,1902\n";
        let e = leer_empresas(csv).unwrap();
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].simbolo, "MMM");
        assert_eq!(e[0].sector, "Industrials");
        assert_eq!(e[0].subindustria, "Industrial Conglomerates");
    }
}
