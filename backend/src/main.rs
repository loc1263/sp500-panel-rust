// Orquestador del pipeline de datos del S&P 500: precios, SEC e indicadores.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::process::ExitCode;
use std::sync::Arc;

use sp500::comun::opciones::Opciones;
use sp500::comun::registro;
use sp500::{cargar_config, pipeline, Resultado};

// Sin argumentos corre todo el pipeline; con nombres de etapa (precios, sec, indicadores) solo esas.
// Los errores de las etapas ya se muestran en el reporte final; aquí solo los de la preparación.
fn main() -> ExitCode {
    match preparar() {
        Ok((cfg, opciones, etapas)) => {
            if pipeline::correr(&cfg, &opciones, &etapas).is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            registro::error("main", &e);
            eprintln!("✖ {e}");
            ExitCode::from(2)
        }
    }
}

fn preparar() -> Resultado<(Arc<sp500::Config>, Opciones, Vec<String>)> {
    let (cfg, args) = cargar_config()?;
    let (etapas, opciones) = Opciones::desde_args(&args)?;
    match registro::iniciar(&cfg.log.carpeta, &cfg.log.prefijo, opciones.parcial(), cfg.log.conservar) {
        Ok(ruta) => registro::info(
            "main",
            format!("sp500 {} · argumentos: [{}] · log: {}", env!("CARGO_PKG_VERSION"), args.join(" "), ruta.display()),
        ),
        Err(e) => eprintln!("⚠ no se pudo iniciar el log: {e}"),
    }
    Ok((Arc::new(cfg), opciones, etapas))
}
