// Etapa de indicadores: calcula, sin descargar, indicadores por trimestre y la valoración actual.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

use crate::Resultado;
use crate::comun::consola::{Consola, miles};
use crate::comun::informe::Informe;
use crate::comun::opciones::Opciones;
use crate::comun::registro;
use crate::comun::salida::Atomico;
use crate::config::Config;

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

pub fn ejecutar(cfg: &Arc<Config>, opciones: &Opciones, consola: &Consola) -> Resultado<Informe> {
    let inicio = Instant::now();
    let progreso = consola.etapa("indicadores");
    let ind = &cfg.indicadores;
    registro::info("indicadores", "iniciando: lectura de los CSV de entrada");
    progreso.mensaje("leyendo CSV…");
    let e = lectura::leer(cfg, opciones)?;
    let salida = opciones.ruta(&ind.salida);
    let salida_valoracion = opciones.ruta(&ind.salida_valoracion);
    registro::info("indicadores", format!("{} símbolos con fundamentales", e.grupos.len()));
    progreso.iniciar(e.grupos.len());

    let mut escritor = Atomico::crear(&salida)?;
    let nombres: Vec<&str> = periodos::COLUMNAS.iter().map(|c| c.0).collect();
    writeln!(escritor, "Symbol,PeriodEnd,FiscalPeriod,{}", nombres.join(","))?;
    let mut valoraciones = Vec::new();
    let mut omitidos = Vec::new();
    let mut n_periodos = 0;

    for (simbolo, filas) in &e.grupos {
        progreso.avanzar();
        let calculados = periodos::calcular(cfg, &e.col, filas);
        for p in &calculados {
            let mut linea = format!("{simbolo},{},{}", p.fin.format(&cfg.general.formato_fecha), p.nombre);
            for (nombre, fmt) in periodos::COLUMNAS {
                escribir(&mut linea, p.v.get(nombre).copied(), *fmt, ind.decimales);
            }
            writeln!(escritor, "{linea}")?;
        }
        n_periodos += calculados.len();
        registro::info("indicadores", format!("{simbolo}: {} períodos", calculados.len()));

        match calculados
            .last()
            .and_then(|ultimo| valoracion::valorar(cfg, &e, simbolo, filas, ultimo))
        {
            Some(v) => {
                // Solo se avisa lo que deja la capitalización vacía; "sin_verificar" es informativo.
                match v.cabecera[3].as_str() {
                    "inconsistente" | "sin_acciones" => registro::aviso(
                        "indicadores",
                        format!(
                            "{simbolo}: sin capitalización, verificación de acciones {}",
                            v.cabecera[3]
                        ),
                    ),
                    otra => registro::info("indicadores", format!("{simbolo}: verificación de acciones {otra}")),
                }
                valoraciones.push(v);
            }
            None => {
                registro::aviso(
                    "indicadores",
                    format!("{simbolo}: omitido de la valoración (sin año fiscal completo o sin precios)"),
                );
                omitidos.push(simbolo.clone());
            }
        }
    }
    escritor.cerrar()?;

    let Some(primera) = valoraciones.first() else {
        return Err("sin datos para la valoración".into());
    };
    let mut escritor_v = Atomico::crear(&salida_valoracion)?;
    let nombres_v: Vec<&str> = primera.campos.iter().map(|c| c.0.as_str()).collect();
    writeln!(
        escritor_v,
        "Symbol,PriceDate,PeriodEnd,SharesCheck,{}",
        nombres_v.join(",")
    )?;
    let mut verificacion: BTreeMap<String, usize> = BTreeMap::new();
    for v in &valoraciones {
        let mut linea = v.cabecera.join(",");
        for (_, x, fmt) in &v.campos {
            escribir(&mut linea, *x, *fmt, ind.decimales);
        }
        writeln!(escritor_v, "{linea}")?;
        *verificacion.entry(v.cabecera[3].clone()).or_default() += 1;
    }
    escritor_v.cerrar()?;

    progreso.terminar(true);
    let resumen_acciones = verificacion
        .iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect::<Vec<_>>()
        .join(" · ");
    registro::info(
        "indicadores",
        format!(
            "terminado: {n_periodos} períodos en {salida}, {} valoraciones en {salida_valoracion}",
            valoraciones.len()
        ),
    );
    registro::info("indicadores", format!("verificación de acciones: {resumen_acciones}"));
    let mut avisos = Vec::new();
    if !omitidos.is_empty() {
        avisos.push(format!(
            "{} omitidos de la valoración (sin año fiscal completo o sin precios): {}",
            omitidos.len(),
            omitidos.join(", ")
        ));
    }
    Ok(Informe {
        etapa: "indicadores",
        procesados: valoraciones.len(),
        fallidos: Vec::new(),
        detalle: vec![
            format!("{} períodos → {salida}", miles(n_periodos)),
            format!("{} valoraciones → {salida_valoracion}", miles(valoraciones.len())),
            format!("verificación de acciones: {resumen_acciones}"),
        ],
        avisos,
        duracion: inicio.elapsed(),
    })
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
