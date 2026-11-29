// Librería del proyecto: tipo de resultado y módulos compartidos.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::error::Error;

pub mod comun;
pub mod config;
pub mod indicadores;
pub mod pipeline;
pub mod precios;
pub mod sec;
pub mod simbolos;

pub use config::*;
pub use simbolos::obtener_simbolos;

pub type Resultado<T> = Result<T, Box<dyn Error + Send + Sync>>;
