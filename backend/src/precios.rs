// Etapa de precios: descarga de Yahoo Finance los precios diarios y los splits del S&P 500 a CSV.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Instant;

use crate::comun::consola::{Consola, miles};
use crate::comun::http::Http;
use crate::comun::informe::Informe;
use crate::comun::opciones::Opciones;
use crate::comun::registro;
use crate::comun::salida::Atomico;
use crate::config::Config;
use crate::{Resultado, simbolos};
use chrono::DateTime;
use reqwest::blocking::Client;
use serde::Deserialize;

#[derive(Deserialize)]
struct Respuesta {
    chart: Chart,
}

#[derive(Deserialize)]
struct Chart {
    result: Option<Vec<Serie>>,
}

#[derive(Deserialize)]
struct Serie {
    timestamp: Option<Vec<i64>>,
    indicators: Indicadores,
    events: Option<Eventos>,
}

#[derive(Deserialize)]
struct Eventos {
    splits: Option<HashMap<String, Split>>,
}

#[derive(Deserialize)]
struct Split {
    date: i64,
    numerator: f64,
    denominator: f64,
}

// Filas de precios y de splits de un símbolo, ya serializadas.
struct Descarga {
    precios: String,
    splits: String,
    n_splits: usize,
}

#[derive(Deserialize)]
struct Indicadores {
    quote: Vec<Cotizacion>,
    adjclose: Option<Vec<AdjClose>>,
}

#[derive(Deserialize)]
struct Cotizacion {
    open: Vec<Option<f64>>,
    high: Vec<Option<f64>>,
    low: Vec<Option<f64>>,
    close: Vec<Option<f64>>,
    volume: Vec<Option<u64>>,
}

#[derive(Deserialize)]
struct AdjClose {
    adjclose: Vec<Option<f64>>,
}

fn descargar(cliente: &Client, cfg: &Config, simbolo: &str) -> Resultado<Descarga> {
    let p = &cfg.precios;
    // Yahoo usa guion en lugar de punto (BRK.B -> BRK-B).
    let url = p
        .url_chart
        .replace("{ticker}", &simbolo.replace('.', "-"))
        .replace("{rango}", &p.rango)
        .replace("{intervalo}", &p.intervalo);
    let resp: Respuesta = cliente.get(url).send()?.error_for_status()?.json()?;
    let serie = resp
        .chart
        .result
        .and_then(|r| r.into_iter().next())
        .ok_or("respuesta sin datos")?;
    let mut splits: Vec<Split> = serie
        .events
        .and_then(|e| e.splits)
        .map(|m| m.into_values().collect())
        .unwrap_or_default();
    splits.sort_by_key(|s| s.date);
    let mut texto_splits = String::new();
    for s in &splits {
        let Some(fecha) = DateTime::from_timestamp(s.date, 0) else {
            continue;
        };
        let _ = writeln!(
            texto_splits,
            "{simbolo},{},{},{}",
            fecha.format(&cfg.general.formato_fecha),
            s.numerator,
            s.denominator
        );
    }
    let tiempos = serie.timestamp.ok_or("respuesta sin fechas")?;
    let q = serie.indicators.quote.into_iter().next().ok_or("sin cotizaciones")?;
    let adj = serie
        .indicators
        .adjclose
        .and_then(|a| a.into_iter().next())
        .map(|a| a.adjclose)
        .unwrap_or_default();

    let mut salida = String::with_capacity(tiempos.len() * 64);
    let decimales = p.decimales;
    let precio = |s: &mut String, v: Option<f64>| {
        if let Some(x) = v {
            let _ = write!(s, "{x:.decimales$}");
        }
        s.push(',');
    };
    for (i, t) in tiempos.iter().enumerate() {
        // Se omiten días sin cierre (datos incompletos).
        let Some(close) = q.close.get(i).copied().flatten() else {
            continue;
        };
        let Some(fecha) = DateTime::from_timestamp(*t, 0) else {
            continue;
        };
        let _ = write!(salida, "{simbolo},{},", fecha.format(&cfg.general.formato_fecha));
        precio(&mut salida, q.open.get(i).copied().flatten());
        precio(&mut salida, q.high.get(i).copied().flatten());
        precio(&mut salida, q.low.get(i).copied().flatten());
        precio(&mut salida, Some(close));
        precio(&mut salida, adj.get(i).copied().flatten());
        if let Some(v) = q.volume.get(i).copied().flatten() {
            let _ = write!(salida, "{v}");
        }
        salida.push('\n');
    }
    Ok(Descarga {
        precios: salida,
        splits: texto_splits,
        n_splits: splits.len(),
    })
}

pub fn ejecutar(cfg: &Arc<Config>, opciones: &Opciones, consola: &Consola) -> Resultado<Informe> {
    let inicio = Instant::now();
    let progreso = consola.etapa("precios");
    let p = &cfg.precios;
    let http = Arc::new(Http::nuevo(
        "precios",
        &p.user_agent,
        p.timeout_s,
        p.intervalo_ms,
        p.reintentos,
        p.espera_reintento_ms,
    )?);

    let empresas = simbolos::empresas(cfg, opciones)?;
    let simbolos = Arc::new(empresas.iter().map(|e| e.simbolo.clone()).collect::<Vec<_>>());
    let total = simbolos.len();
    registro::info(
        "precios",
        format!(
            "iniciando: {total} símbolos, {} hilos, rango {}, intervalo {}",
            p.hilos, p.rango, p.intervalo
        ),
    );
    progreso.iniciar(total);

    let siguiente = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel::<(String, Resultado<Descarga>)>();

    let hilos: Vec<_> = (0..cfg.precios.hilos)
        .map(|_| {
            let (http, cfg, simbolos, siguiente, tx) = (
                http.clone(),
                cfg.clone(),
                simbolos.clone(),
                siguiente.clone(),
                tx.clone(),
            );
            thread::spawn(move || {
                loop {
                    let i = siguiente.fetch_add(1, Ordering::SeqCst);
                    let Some(s) = simbolos.get(i) else { break };
                    let r = http.reintentar(s, |c| descargar(c, &cfg, s));
                    if tx.send((s.clone(), r)).is_err() {
                        break;
                    }
                }
            })
        })
        .collect();
    drop(tx);

    let mut resultados = Vec::new();
    let mut fallidos = Vec::new();
    for (simbolo, r) in rx.iter() {
        progreso.avanzar();
        match r {
            Ok(d) => {
                let filas = d.precios.bytes().filter(|&b| b == b'\n').count();
                registro::info("precios", format!("{simbolo}: {filas} filas, {} splits", d.n_splits));
                resultados.push((simbolo, d));
            }
            Err(e) => {
                let mensaje = format!("{simbolo}: {e}");
                registro::error("precios", &mensaje);
                progreso.error(&mensaje);
                fallidos.push(mensaje);
            }
        }
    }
    for h in hilos {
        let _ = h.join();
    }

    // Referencias de mercado: si alguna falla, el análisis usa su alternativa y queda un aviso.
    let mut referencias = String::new();
    let mut avisos: Vec<String> = Vec::new();
    for r in &p.referencias {
        match http.reintentar(r, |c| descargar(c, cfg, r)) {
            Ok(d) => {
                registro::info(
                    "precios",
                    format!(
                        "referencia {r}: {} filas",
                        d.precios.bytes().filter(|&b| b == b'\n').count()
                    ),
                );
                referencias.push_str(&d.precios);
            }
            Err(e) => {
                let mensaje = format!("referencia {r}: {e}");
                registro::error("precios", &mensaje);
                progreso.error(&mensaje);
                avisos.push(mensaje);
            }
        }
    }

    resultados.sort_by(|a, b| a.0.cmp(&b.0));
    let salida = opciones.ruta(&cfg.precios.salida);
    let salida_splits = opciones.ruta(&cfg.precios.salida_splits);
    let mut escritor = Atomico::crear(&salida)?;
    escritor.write_all(b"Symbol,Date,Open,High,Low,Close,AdjClose,Volume\n")?;
    let mut escritor_s = Atomico::crear(&salida_splits)?;
    escritor_s.write_all(b"Symbol,Date,Numerator,Denominator\n")?;
    let mut n = 0;
    let mut n_splits = 0;
    for (_, d) in &resultados {
        escritor.write_all(d.precios.as_bytes())?;
        escritor_s.write_all(d.splits.as_bytes())?;
        n += d.precios.bytes().filter(|&b| b == b'\n').count();
        n_splits += d.n_splits;
    }
    escritor.cerrar()?;
    escritor_s.cerrar()?;

    let salida_referencias = opciones.ruta(&cfg.precios.salida_referencias);
    let mut escritor_r = Atomico::crear(&salida_referencias)?;
    escritor_r.write_all(b"Symbol,Date,Open,High,Low,Close,AdjClose,Volume\n")?;
    escritor_r.write_all(referencias.as_bytes())?;
    escritor_r.cerrar()?;

    let salida_empresas = opciones.ruta(&cfg.general.salida_empresas);
    simbolos::guardar(&empresas, &salida_empresas)?;

    progreso.terminar(fallidos.is_empty());
    registro::info(
        "precios",
        format!(
            "terminado: {n} filas en {salida}, {n_splits} splits en {salida_splits}, {} fallidos",
            fallidos.len()
        ),
    );
    fallidos.sort();

    // Un símbolo cuyo último precio es anterior al del resto (p. ej. Yahoo sin cierres tras un split) queda desactualizado.
    let ultimas: Vec<(&str, &str)> = resultados
        .iter()
        .filter_map(|(s, d)| Some((s.as_str(), d.precios.lines().last()?.split(',').nth(1)?)))
        .collect();
    let mas_reciente = ultimas.iter().map(|(_, f)| *f).max().unwrap_or("");
    let desactualizados: Vec<String> = ultimas
        .iter()
        .filter(|(_, f)| *f < mas_reciente)
        .map(|(s, f)| format!("{s}: último precio {f}, el resto llega al {mas_reciente}"))
        .collect();
    for a in &desactualizados {
        registro::aviso("precios", a);
    }
    avisos.extend(desactualizados);
    Ok(Informe {
        etapa: "precios",
        procesados: resultados.len(),
        fallidos,
        detalle: vec![
            format!("{} filas → {salida}", miles(n)),
            format!("{} splits → {salida_splits}", miles(n_splits)),
            format!("{} empresas con sector → {salida_empresas}", miles(empresas.len())),
            format!(
                "{} referencias de mercado → {salida_referencias}",
                p.referencias.len() - avisos.iter().filter(|a| a.starts_with("referencia ")).count()
            ),
        ],
        avisos,
        duracion: inicio.elapsed(),
    })
}
