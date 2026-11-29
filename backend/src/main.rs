// Orquestador del pipeline de datos del S&P 500: precios, SEC e indicadores.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::process::ExitCode;
use std::sync::Arc;

use sp500::comun::opciones::Opciones;
use sp500::comun::registro;
use sp500::{Resultado, cargar_config, pipeline};

// Sin argumentos corre todo el pipeline; con nombres de etapa (precios, sec, indicadores) solo esas.
// Los errores de las etapas ya se muestran en el reporte final; aquí solo los de la preparación.
const AYUDA: &str = "Pipeline de datos del S&P 500.

Uso: sp500 [ETAPAS...] [OPCIONES]

Etapas (sin ninguna se corren todas, respetando sus dependencias):
  precios       precios, splits, sector, índice y tasa libre de riesgo (Yahoo Finance)
  sec           estados financieros de los 10-K y 10-Q (SEC EDGAR)
  indicadores   indicadores, capitalización y múltiplos (usa los CSV de las otras etapas)

Opciones:
  --simbolos A,B,C   solo esas empresas; escribe archivos *_parcial (para pruebas)
  --limite N         solo las primeras N empresas; escribe archivos *_parcial
  --anios N          años de fundamentales (por defecto, el de config.toml)
  --config RUTA      otro archivo de configuración (por defecto, config.toml)
  -h, --help         esta ayuda
";

fn main() -> ExitCode {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        print!("{AYUDA}");
        return ExitCode::SUCCESS;
    }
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
    match registro::iniciar(
        &cfg.log.carpeta,
        &cfg.log.prefijo,
        opciones.parcial(),
        cfg.log.conservar,
    ) {
        Ok(ruta) => registro::info(
            "main",
            format!(
                "sp500 {} · argumentos: [{}] · log: {}",
                env!("CARGO_PKG_VERSION"),
                args.join(" "),
                ruta.display()
            ),
        ),
        Err(e) => eprintln!("⚠ no se pudo iniciar el log: {e}"),
    }
    Ok((Arc::new(cfg), opciones, etapas))
}
