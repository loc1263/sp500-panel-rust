// Orquestador del pipeline de datos del S&P 500: precios, SEC e indicadores.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::sync::Arc;

use sp500_precios::comun::opciones::Opciones;
use sp500_precios::{cargar_config, pipeline, Resultado};

// Sin argumentos corre todo el pipeline; con nombres de etapa (precios, sec, indicadores) solo esas.
fn main() -> Resultado<()> {
    let (cfg, args) = cargar_config()?;
    let (etapas, opciones) = Opciones::desde_args(&args)?;
    pipeline::correr(&Arc::new(cfg), &opciones, &etapas)?;
    Ok(())
}
