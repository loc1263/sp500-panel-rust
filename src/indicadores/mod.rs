// Etapa de indicadores: calcula, sin descargar, indicadores por trimestre y la valoración actual.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use crate::comun::informe::Informe;
use crate::comun::opciones::Opciones;
use crate::comun::salida::Atomico;
use crate::comun::tiempo;
use crate::config::Config;
use crate::Resultado;

mod estadisticas;
mod lectura;
mod periodos;
mod valoracion;

#[derive(Clone, Copy)]
pub enum Fmt {
    Monto,
    Ratio,
}

pub type Valores = HashMap<&'static str, f64>;

// Solo si el denominador es positivo; con denominador nulo o negativo el ratio no tiene sentido.
pub fn ratio(n: Option<f64>, d: Option<f64>) -> Option<f64> {
    match (n, d) {
        (Some(n), Some(d)) if d > 0.0 => Some(n / d),
        _ => None,
    }
}

pub fn variacion(actual: Option<f64>, previo: Option<f64>) -> Option<f64> {
    match (actual, previo) {
        (Some(a), Some(p)) if p > 0.0 => Some(a / p - 1.0),
        _ => None,
    }
}

fn escribir(linea: &mut String, x: Option<f64>, fmt: Fmt, decimales: usize) {
    use std::fmt::Write as _;
    linea.push(',');
    if let Some(x) = x {
        let _ = match fmt {
            Fmt::Monto => write!(linea, "{x:.0}"),
            Fmt::Ratio => write!(linea, "{x:.decimales$}"),
        };
    }
}

pub fn ejecutar(cfg: &Arc<Config>, opciones: &Opciones) -> Resultado<Informe> {
    let inicio = Instant::now();
    let ind = &cfg.indicadores;
    let mut e = lectura::leer(cfg)?;
    if let Some(s) = &opciones.simbolos {
        e.grupos.retain(|(simbolo, _)| s.contains(simbolo));
    }
    if let Some(n) = opciones.limite {
        e.grupos.truncate(n);
    }

    let mut escritor = Atomico::crear(&ind.salida)?;
    let nombres: Vec<&str> = periodos::COLUMNAS.iter().map(|c| c.0).collect();
    writeln!(escritor, "Symbol,PeriodEnd,FiscalPeriod,{}", nombres.join(","))?;
    let mut valoraciones = Vec::new();
    let mut omitidos = Vec::new();
    let mut n_periodos = 0;

    for (simbolo, filas) in &e.grupos {
        let calculados = periodos::calcular(cfg, &e.col, filas);
        for p in &calculados {
            let mut linea = format!("{simbolo},{},{}", p.fin.format(&cfg.general.formato_fecha), p.nombre);
            for (nombre, fmt) in periodos::COLUMNAS {
                escribir(&mut linea, p.v.get(nombre).copied(), *fmt, ind.decimales);
            }
            writeln!(escritor, "{linea}")?;
        }
        n_periodos += calculados.len();

        match calculados.last().and_then(|ultimo| valoracion::valorar(cfg, &e, simbolo, filas, ultimo)) {
            Some(v) => valoraciones.push(v),
            None => omitidos.push(simbolo.clone()),
        }
    }
    escritor.cerrar()?;

    let Some(primera) = valoraciones.first() else {
        return Err("sin datos para la valoración".into());
    };
    let mut escritor_v = Atomico::crear(&ind.salida_valoracion)?;
    let nombres_v: Vec<&str> = primera.campos.iter().map(|c| c.0.as_str()).collect();
    writeln!(escritor_v, "Symbol,PriceDate,PeriodEnd,SharesCheck,{}", nombres_v.join(","))?;
    for v in &valoraciones {
        let mut linea = v.cabecera.join(",");
        for (_, x, fmt) in &v.campos {
            escribir(&mut linea, *x, *fmt, ind.decimales);
        }
        writeln!(escritor_v, "{linea}")?;
    }
    escritor_v.cerrar()?;

    println!("{n_periodos} períodos de {} símbolos guardados en {}", e.grupos.len(), ind.salida);
    println!("{} valoraciones guardadas en {}", valoraciones.len(), ind.salida_valoracion);
    if !omitidos.is_empty() {
        println!(
            "Sin año fiscal completo o sin precios, omitidos de la valoración ({}): {}",
            omitidos.len(),
            omitidos.join(", ")
        );
    }
    let duracion = inicio.elapsed();
    println!("Tiempo total: {}", tiempo::formato(duracion));
    Ok(Informe { etapa: "indicadores", procesados: valoraciones.len(), fallidos: Vec::new(), duracion })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_exige_denominador_positivo() {
        assert_eq!(ratio(Some(10.0), Some(4.0)), Some(2.5));
        assert_eq!(ratio(Some(-10.0), Some(4.0)), Some(-2.5));
        assert_eq!(ratio(Some(10.0), Some(0.0)), None);
        assert_eq!(ratio(Some(10.0), Some(-4.0)), None);
        assert_eq!(ratio(None, Some(4.0)), None);
        assert_eq!(ratio(Some(10.0), None), None);
    }

    #[test]
    fn variacion_exige_base_positiva() {
        assert!((variacion(Some(120.0), Some(100.0)).unwrap() - 0.2).abs() < 1e-12);
        assert_eq!(variacion(Some(50.0), Some(-100.0)), None);
        assert_eq!(variacion(Some(50.0), Some(0.0)), None);
    }
}
