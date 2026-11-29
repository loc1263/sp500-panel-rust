// Descarga 5 años de precios diarios de las acciones del S&P 500 y los guarda en un CSV.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use chrono::DateTime;
use reqwest::blocking::Client;
use serde::Deserialize;
use sp500_precios::{cargar_config, obtener_simbolos, Config, Resultado};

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
        let Some(fecha) = DateTime::from_timestamp(s.date, 0) else { continue };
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
        let Some(close) = q.close.get(i).copied().flatten() else { continue };
        let Some(fecha) = DateTime::from_timestamp(*t, 0) else { continue };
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
    Ok(Descarga { precios: salida, splits: texto_splits, n_splits: splits.len() })
}

fn descargar_con_reintentos(cliente: &Client, cfg: &Config, simbolo: &str) -> Resultado<Descarga> {
    let mut ultimo = None;
    for intento in 1..=cfg.precios.reintentos {
        match descargar(cliente, cfg, simbolo) {
            Ok(f) => return Ok(f),
            Err(e) => {
                ultimo = Some(e);
                thread::sleep(Duration::from_millis(cfg.precios.espera_reintento_ms * intento as u64));
            }
        }
    }
    Err(ultimo.unwrap())
}

fn main() -> Resultado<()> {
    let inicio = Instant::now();
    let (cfg, _) = cargar_config()?;
    let cfg = Arc::new(cfg);
    let cliente = Client::builder()
        .user_agent(&cfg.precios.user_agent)
        .timeout(Duration::from_secs(cfg.precios.timeout_s))
        .build()?;

    let simbolos = Arc::new(obtener_simbolos(&cliente, &cfg.general.url_constituyentes)?);
    let total = simbolos.len();
    println!("{total} símbolos del S&P 500");

    let siguiente = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel::<(String, Resultado<Descarga>)>();

    let hilos: Vec<_> = (0..cfg.precios.hilos)
        .map(|_| {
            let (cliente, cfg, simbolos, siguiente, tx) =
                (cliente.clone(), cfg.clone(), simbolos.clone(), siguiente.clone(), tx.clone());
            thread::spawn(move || loop {
                let i = siguiente.fetch_add(1, Ordering::SeqCst);
                let Some(s) = simbolos.get(i) else { break };
                let r = descargar_con_reintentos(&cliente, &cfg, s);
                if tx.send((s.clone(), r)).is_err() {
                    break;
                }
            })
        })
        .collect();
    drop(tx);

    let mut resultados = Vec::new();
    let mut fallidos = Vec::new();
    for (hecho, (simbolo, r)) in rx.iter().enumerate() {
        match r {
            Ok(filas) => {
                println!("[{}/{total}] {simbolo}", hecho + 1);
                resultados.push((simbolo, filas));
            }
            Err(e) => {
                eprintln!("[{}/{total}] {simbolo}: error: {e}", hecho + 1);
                fallidos.push(simbolo);
            }
        }
    }
    for h in hilos {
        let _ = h.join();
    }

    resultados.sort_by(|a, b| a.0.cmp(&b.0));
    let mut escritor = BufWriter::with_capacity(1 << 20, File::create(&cfg.precios.salida)?);
    escritor.write_all(b"Symbol,Date,Open,High,Low,Close,AdjClose,Volume\n")?;
    let mut escritor_s = BufWriter::new(File::create(&cfg.precios.salida_splits)?);
    escritor_s.write_all(b"Symbol,Date,Numerator,Denominator\n")?;
    let mut n = 0;
    let mut n_splits = 0;
    for (_, d) in &resultados {
        escritor.write_all(d.precios.as_bytes())?;
        escritor_s.write_all(d.splits.as_bytes())?;
        n += d.precios.bytes().filter(|&b| b == b'\n').count();
        n_splits += d.n_splits;
    }
    escritor.flush()?;
    escritor_s.flush()?;

    println!("{n} filas de {} símbolos guardadas en {}", resultados.len(), cfg.precios.salida);
    println!("{n_splits} splits guardados en {}", cfg.precios.salida_splits);
    if !fallidos.is_empty() {
        fallidos.sort();
        println!("Fallaron {}: {}", fallidos.len(), fallidos.join(", "));
    }
    let seg = inicio.elapsed().as_secs_f64();
    println!("Tiempo total: {}m {:.1}s", (seg / 60.0) as u64, seg % 60.0);
    Ok(())
}
