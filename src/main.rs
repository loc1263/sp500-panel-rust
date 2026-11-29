// Orquestador del pipeline de datos del S&P 500.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::sync::Arc;

use sp500_precios::comun::opciones::Opciones;
use sp500_precios::{cargar_config, indicadores, precios, sec, Resultado};

fn main() -> Resultado<()> {
    let (cfg, args) = cargar_config()?;
    let (etapas, opciones) = Opciones::desde_args(&args)?;
    let cfg = Arc::new(cfg);
    for etapa in &etapas {
        match etapa.as_str() {
            "precios" => precios::ejecutar(&cfg, &opciones)?,
            "sec" => sec::ejecutar(&cfg, &opciones)?,
            "indicadores" => indicadores::ejecutar(&cfg, &opciones)?,
            otra => return Err(format!("etapa desconocida: {otra}").into()),
        };
    }
    Ok(())
}
