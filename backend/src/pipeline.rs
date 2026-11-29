// Ejecución del pipeline: ordena las etapas según sus dependencias y las corre, en paralelo si es posible.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashSet;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use chrono::Local;

use crate::comun::consola::{self, Consola};
use crate::comun::informe::Informe;
use crate::comun::opciones::Opciones;
use crate::comun::{registro, tiempo};
use crate::config::{Config, EtapaConfig};
use crate::{Resultado, carteras, indicadores, precios, sec};

fn ejecutar_etapa(nombre: &str, cfg: &Arc<Config>, opciones: &Opciones, consola: &Consola) -> Resultado<Informe> {
    match nombre {
        "precios" => precios::ejecutar(cfg, opciones, consola),
        "sec" => sec::ejecutar(cfg, opciones, consola),
        "indicadores" => indicadores::ejecutar(cfg, opciones, consola),
        "carteras" => carteras::ejecutar(cfg, opciones, consola),
        otra => Err(format!("etapa desconocida: {otra}").into()),
    }
}

// Corre las etapas elegidas (todas si `seleccion` está vacía). Una dependencia que no fue elegida
// se da por cumplida: se asume que sus archivos ya existen.
pub fn correr(cfg: &Arc<Config>, opciones: &Opciones, seleccion: &[String]) -> Resultado<Vec<Informe>> {
    let inicio = Instant::now();
    let pipeline = &cfg.pipeline;
    for s in seleccion {
        if !pipeline.etapas.iter().any(|e| &e.nombre == s) {
            return Err(format!("etapa desconocida: {s}").into());
        }
    }
    let mut pendientes: Vec<&EtapaConfig> = pipeline
        .etapas
        .iter()
        .filter(|e| seleccion.is_empty() || seleccion.contains(&e.nombre))
        .collect();
    let elegidas: HashSet<String> = pendientes.iter().map(|e| e.nombre.clone()).collect();

    let nombres: Vec<String> = pendientes.iter().map(|e| e.nombre.clone()).collect();
    let modo = if opciones.parcial() {
        "parcial (archivos con sufijo _parcial)"
    } else {
        "completo"
    };
    consola::banner(
        &Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        modo,
        &nombres,
        pipeline.paralelo,
    );
    registro::info(
        "pipeline",
        format!(
            "modo {modo}; etapas {}; paralelo {}; máximo de fallidos {}",
            nombres.join(", "),
            pipeline.paralelo,
            pipeline.max_fallidos
        ),
    );

    let consola = Consola::nueva();
    let mut hechas: HashSet<String> = HashSet::new();
    let mut informes: Vec<Informe> = Vec::new();
    let mut error: Option<String> = None;

    while !pendientes.is_empty() && error.is_none() {
        let (mut listas, resto): (Vec<_>, Vec<_>) = pendientes
            .into_iter()
            .partition(|e| e.depende.iter().all(|d| hechas.contains(d) || !elegidas.contains(d)));
        if listas.is_empty() {
            error = Some("dependencias circulares en [pipeline.etapas]".to_string());
            break;
        }
        pendientes = resto;
        if !pipeline.paralelo {
            let primera = listas.remove(0);
            pendientes.splice(0..0, listas);
            listas = vec![primera];
        }

        let consola = &consola;
        let resultados: Vec<(String, Resultado<Informe>)> = thread::scope(|s| {
            let hilos: Vec<_> = listas
                .iter()
                .map(|e| {
                    (
                        e.nombre.as_str(),
                        s.spawn(move || ejecutar_etapa(&e.nombre, cfg, opciones, consola)),
                    )
                })
                .collect();
            hilos
                .into_iter()
                .map(|(n, h)| {
                    let r = h
                        .join()
                        .unwrap_or_else(|_| Err(format!("la etapa {n} terminó con un pánico").into()));
                    (n.to_string(), r)
                })
                .collect()
        });

        for (nombre, r) in resultados {
            match r {
                Ok(inf) if inf.fallidos.len() > pipeline.max_fallidos => {
                    let mensaje = format!(
                        "la etapa {nombre} tuvo {} símbolos fallidos (máximo permitido {})",
                        inf.fallidos.len(),
                        pipeline.max_fallidos
                    );
                    registro::error("pipeline", &mensaje);
                    error.get_or_insert(mensaje);
                    informes.push(inf);
                }
                Ok(inf) => {
                    registro::info(
                        "pipeline",
                        format!(
                            "etapa {nombre} terminada: {} procesados, {} fallidos, {}",
                            inf.procesados,
                            inf.fallidos.len(),
                            tiempo::formato(inf.duracion)
                        ),
                    );
                    hechas.insert(nombre);
                    informes.push(inf);
                }
                Err(e) => {
                    let mensaje = format!("la etapa {nombre} falló: {e}");
                    registro::error("pipeline", &mensaje);
                    error.get_or_insert(mensaje);
                }
            }
        }
    }

    let total = inicio.elapsed();
    let ruta_log = registro::ruta().map(|r| r.display().to_string());
    consola::reporte(&informes, total, error.as_deref(), ruta_log.as_deref());
    match error {
        Some(e) => {
            registro::error("pipeline", format!("detenido tras {}: {e}", tiempo::formato(total)));
            Err(e.into())
        }
        None => {
            registro::info(
                "pipeline",
                format!("terminado sin errores en {}", tiempo::formato(total)),
            );
            Ok(informes)
        }
    }
}
