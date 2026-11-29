// Ejecución del pipeline: ordena las etapas según sus dependencias y las corre, en paralelo si es posible.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashSet;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use crate::comun::informe::Informe;
use crate::comun::opciones::Opciones;
use crate::comun::tiempo;
use crate::config::{Config, EtapaConfig};
use crate::{indicadores, precios, sec, Resultado};

fn ejecutar_etapa(nombre: &str, cfg: &Arc<Config>, opciones: &Opciones) -> Resultado<Informe> {
    match nombre {
        "precios" => precios::ejecutar(cfg, opciones),
        "sec" => sec::ejecutar(cfg, opciones),
        "indicadores" => indicadores::ejecutar(cfg, opciones),
        otra => Err(format!("etapa desconocida: {otra}").into()),
    }
}

// Corre las etapas elegidas (todas si `seleccion` está vacía). Una dependencia que no fue elegida
// se da por cumplida: se asume que sus archivos ya existen.
pub fn correr(cfg: &Arc<Config>, opciones: &Opciones, seleccion: &[String]) -> Resultado<Vec<Informe>> {
    let inicio = Instant::now();
    let pipeline = &cfg.pipeline;
    if opciones.parcial() {
        println!("Modo parcial: los archivos se leen y escriben con el sufijo _parcial.");
    }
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
    let mut hechas: HashSet<String> = HashSet::new();
    let mut informes: Vec<Informe> = Vec::new();
    let mut error: Option<String> = None;

    while !pendientes.is_empty() && error.is_none() {
        let (mut listas, resto): (Vec<_>, Vec<_>) = pendientes
            .into_iter()
            .partition(|e| e.depende.iter().all(|d| hechas.contains(d) || !elegidas.contains(d)));
        if listas.is_empty() {
            return Err("dependencias circulares en [pipeline.etapas]".into());
        }
        pendientes = resto;
        if !pipeline.paralelo {
            let primera = listas.remove(0);
            pendientes.splice(0..0, listas);
            listas = vec![primera];
        }

        let resultados: Vec<(String, Resultado<Informe>)> = thread::scope(|s| {
            let hilos: Vec<_> = listas
                .iter()
                .map(|e| (e.nombre.as_str(), s.spawn(move || ejecutar_etapa(&e.nombre, cfg, opciones))))
                .collect();
            hilos
                .into_iter()
                .map(|(n, h)| {
                    let r = h.join().unwrap_or_else(|_| Err(format!("la etapa {n} terminó con un pánico").into()));
                    (n.to_string(), r)
                })
                .collect()
        });

        for (nombre, r) in resultados {
            match r {
                Ok(inf) if inf.fallidos.len() > pipeline.max_fallidos => {
                    error.get_or_insert(format!(
                        "la etapa {nombre} tuvo {} símbolos fallidos (máximo {}): {}",
                        inf.fallidos.len(),
                        pipeline.max_fallidos,
                        inf.fallidos.join(", ")
                    ));
                    informes.push(inf);
                }
                Ok(inf) => {
                    hechas.insert(nombre);
                    informes.push(inf);
                }
                Err(e) => {
                    error.get_or_insert(format!("la etapa {nombre} falló: {e}"));
                }
            }
        }
    }

    println!("\nResumen del pipeline:");
    for i in &informes {
        println!(
            "  {:<12} {:>5} procesados, {} fallidos, {}",
            i.etapa,
            i.procesados,
            i.fallidos.len(),
            tiempo::formato(i.duracion)
        );
    }
    println!("  Tiempo total del pipeline: {}", tiempo::formato(inicio.elapsed()));

    match error {
        Some(e) => Err(format!("pipeline detenido: {e}").into()),
        None => Ok(informes),
    }
}
