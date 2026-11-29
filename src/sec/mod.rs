// Etapa SEC: descarga companyfacts de EDGAR y genera el CSV largo y la tabla de fundamentales.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Instant;

use chrono::{Months, Utc};
use serde::Deserialize;

use crate::comun::http::Http;
use crate::comun::informe::Informe;
use crate::comun::opciones::Opciones;
use crate::comun::salida::Atomico;
use crate::comun::tiempo;
use crate::config::Config;
use crate::{simbolos, Resultado};

mod companyfacts;
mod fundamentales;

use companyfacts::CompanyFacts;

#[derive(Deserialize)]
struct EntradaTicker {
    cik_str: u64,
    ticker: String,
}

struct Salida {
    largo: String,
    n_largo: usize,
    fund: String,
    n_fund: usize,
}

fn procesar(sec: &Http, cfg: &Config, simbolo: &str, cik: u64, corte: &str) -> Resultado<Salida> {
    let url = cfg.sec.url_companyfacts.replace("{cik}", &format!("{cik:010}"));
    let datos: CompanyFacts = sec.json(&url)?;
    let (largo, n_largo) = companyfacts::filas(simbolo, cik, &datos, &cfg.sec.formularios, corte);
    let (fund, n_fund) = fundamentales::tabla(simbolo, cik, &datos, cfg, corte);
    Ok(Salida { largo, n_largo, fund, n_fund })
}

pub fn ejecutar(cfg: &Arc<Config>, opciones: &Opciones) -> Resultado<Informe> {
    let inicio = Instant::now();
    let s = &cfg.sec;
    let sec = Arc::new(Http::nuevo(&s.user_agent, s.timeout_s, s.intervalo_ms, s.reintentos, s.espera_reintento_ms)?);

    let simbolos = simbolos::lista(cfg, opciones)?;

    let tickers: HashMap<String, EntradaTicker> = sec.json(&cfg.sec.url_tickers)?;
    let ciks: HashMap<String, u64> =
        tickers.into_values().map(|e| (e.ticker.to_uppercase(), e.cik_str)).collect();

    let corte = Utc::now()
        .date_naive()
        .checked_sub_months(Months::new(12 * opciones.anios.unwrap_or(cfg.sec.anios)))
        .ok_or("rango de años inválido")?
        .format(&cfg.general.formato_fecha)
        .to_string();

    let mut trabajo = Vec::new();
    let mut sin_cik = Vec::new();
    for s in simbolos {
        // La SEC escribe BRK-B donde el índice usa BRK.B.
        match ciks.get(&s.replace('.', "-")) {
            Some(&cik) => trabajo.push((s, cik)),
            None => sin_cik.push(s),
        }
    }
    let total = trabajo.len();
    println!("{total} símbolos, formularios {} desde {corte}", cfg.sec.formularios.join(" y "));

    let trabajo = Arc::new(trabajo);
    let siguiente = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel();

    let hilos: Vec<_> = (0..cfg.sec.hilos)
        .map(|_| {
            let (sec, cfg, trabajo, siguiente, tx) =
                (sec.clone(), cfg.clone(), trabajo.clone(), siguiente.clone(), tx.clone());
            let corte = corte.clone();
            thread::spawn(move || loop {
                let i = siguiente.fetch_add(1, Ordering::SeqCst);
                let Some((simbolo, cik)) = trabajo.get(i) else { break };
                let r = procesar(&sec, &cfg, simbolo, *cik, &corte);
                if tx.send((i, simbolo.clone(), r)).is_err() {
                    break;
                }
            })
        })
        .collect();
    drop(tx);

    // Se escribe a medida que llegan los resultados, pero en el orden de la lista de símbolos,
    // para que la salida sea idéntica entre ejecuciones sin acumular todo en memoria.
    let salida = opciones.ruta(&cfg.sec.salida);
    let salida_fundamentales = opciones.ruta(&cfg.fundamentales.salida);
    let mut escritor = Atomico::crear(&salida)?;
    escritor.write_all(b"Symbol,CIK,Taxonomy,Concept,Unit,Start,End,Value,Form,FY,FP,Filed,Accession,Frame\n")?;
    let mut escritor_f = Atomico::crear(&salida_fundamentales)?;
    let columnas: Vec<&str> = cfg.fundamentales.metricas.iter().map(|m| m.nombre.as_str()).collect();
    writeln!(escritor_f, "Symbol,CIK,PeriodEnd,PeriodType,{}", columnas.join(","))?;

    let mut filas_total = 0;
    let mut fund_total = 0;
    let mut errores: Vec<String> = Vec::new();
    let mut pendientes: HashMap<usize, (String, Resultado<Salida>)> = HashMap::new();
    let mut proximo = 0;
    for (i, simbolo, r) in rx.iter() {
        pendientes.insert(i, (simbolo, r));
        while let Some((simbolo, r)) = pendientes.remove(&proximo) {
            proximo += 1;
            match r {
                Ok(s) => {
                    escritor.write_all(s.largo.as_bytes())?;
                    escritor_f.write_all(s.fund.as_bytes())?;
                    filas_total += s.n_largo;
                    fund_total += s.n_fund;
                    println!("[sec {proximo}/{total}] {simbolo}: {} filas, {} períodos", s.n_largo, s.n_fund);
                }
                Err(e) => {
                    println!("[sec {proximo}/{total}] {simbolo}: error: {e}");
                    errores.push(format!("{simbolo}: {e}"));
                }
            }
        }
    }
    escritor.cerrar()?;
    escritor_f.cerrar()?;
    for h in hilos {
        let _ = h.join();
    }

    println!(
        "{filas_total} filas de {} símbolos guardadas en {}",
        total - errores.len(),
        salida
    );
    println!("{fund_total} períodos guardados en {salida_fundamentales}");
    if !sin_cik.is_empty() {
        println!("Sin CIK en la SEC ({}): {}", sin_cik.len(), sin_cik.join(", "));
    }
    if !errores.is_empty() {
        println!("Errores ({}):", errores.len());
        for e in &errores {
            println!("  {e}");
        }
    }
    let duracion = inicio.elapsed();
    println!("Tiempo total: {}", tiempo::formato(duracion));
    let mut fallidos = errores;
    fallidos.extend(sin_cik.iter().map(|s| format!("{s}: sin CIK")));
    Ok(Informe { etapa: "sec", procesados: total - fallidos.len().min(total), fallidos, duracion })
}
