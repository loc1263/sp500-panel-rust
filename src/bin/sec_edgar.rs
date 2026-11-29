// Descarga los datos XBRL (companyfacts) de los 10-K y 10-Q del S&P 500 desde SEC EDGAR y los guarda en un CSV.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Months, NaiveDate, Utc};
use reqwest::blocking::Client;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use sp500_precios::{cargar_config, obtener_simbolos, Config, Fundamentales, Resultado, Tipo};

// Reparte las solicitudes de todos los hilos a un ritmo máximo común.
struct ClienteSec {
    cliente: Client,
    siguiente: Mutex<Instant>,
    intervalo: Duration,
    reintentos: u32,
    espera_reintento: Duration,
}

impl ClienteSec {
    fn esperar_turno(&self) {
        let espera = {
            let mut s = self.siguiente.lock().unwrap();
            let turno = (*s).max(Instant::now());
            *s = turno + self.intervalo;
            turno - Instant::now().min(turno)
        };
        if !espera.is_zero() {
            thread::sleep(espera);
        }
    }

    fn json<T: DeserializeOwned>(&self, url: &str) -> Resultado<T> {
        let mut ultimo: Option<Box<dyn Error + Send + Sync>> = None;
        for intento in 1..=self.reintentos {
            self.esperar_turno();
            let r = self
                .cliente
                .get(url)
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.json());
            match r {
                Ok(v) => return Ok(v),
                Err(e) => {
                    ultimo = Some(e.into());
                    thread::sleep(self.espera_reintento * intento);
                }
            }
        }
        Err(ultimo.unwrap())
    }
}

#[derive(Deserialize)]
struct EntradaTicker {
    cik_str: u64,
    ticker: String,
}

// taxonomía -> concepto -> unidad -> hechos
#[derive(Deserialize)]
struct CompanyFacts {
    facts: HashMap<String, HashMap<String, Concepto>>,
}

#[derive(Deserialize)]
struct Concepto {
    units: HashMap<String, Vec<Hecho>>,
}

#[derive(Deserialize)]
struct Hecho {
    start: Option<String>,
    end: String,
    val: serde_json::Value,
    accn: String,
    fy: Option<i64>,
    fp: Option<String>,
    form: String,
    filed: String,
    frame: Option<String>,
}

// Convierte los hechos de un símbolo en filas CSV; devuelve el texto y la cantidad de filas.
fn filas(simbolo: &str, cik: u64, datos: &CompanyFacts, formularios: &[String], corte: &str) -> (String, usize) {
    let mut salida = String::new();
    let mut n = 0;
    let mut taxonomias: Vec<_> = datos.facts.iter().collect();
    taxonomias.sort_by_key(|(t, _)| t.as_str());
    for (taxonomia, conceptos) in taxonomias {
        let mut conceptos: Vec<_> = conceptos.iter().collect();
        conceptos.sort_by_key(|(c, _)| c.as_str());
        for (concepto, c) in conceptos {
            let mut unidades: Vec<_> = c.units.iter().collect();
            unidades.sort_by_key(|(u, _)| u.as_str());
            for (unidad, hechos) in unidades {
                for h in hechos {
                    if !formularios.contains(&h.form) || h.filed.as_str() < corte {
                        continue;
                    }
                    let valor = match &h.val {
                        serde_json::Value::Number(v) => v.to_string(),
                        _ => continue,
                    };
                    let _ = write!(
                        salida,
                        "{simbolo},{cik},{taxonomia},{concepto},{unidad},{},{},{valor},{},",
                        h.start.as_deref().unwrap_or(""),
                        h.end,
                        h.form
                    );
                    if let Some(fy) = h.fy {
                        let _ = write!(salida, "{fy}");
                    }
                    let _ = writeln!(
                        salida,
                        ",{},{},{},{}",
                        h.fp.as_deref().unwrap_or(""),
                        h.filed,
                        h.accn,
                        h.frame.as_deref().unwrap_or("")
                    );
                    n += 1;
                }
            }
        }
    }
    (salida, n)
}

// Por cada (inicio, fin) conserva el hecho presentado más recientemente (reexpresiones), solo numéricos.
fn ultimos<'a>(hechos: &'a [Hecho], formularios: &[String], corte: &str) -> Vec<&'a Hecho> {
    let mut por_periodo: HashMap<(Option<&str>, &str), &Hecho> = HashMap::new();
    for h in hechos {
        if !formularios.contains(&h.form) || h.filed.as_str() < corte || !h.val.is_number() {
            continue;
        }
        let clave = (h.start.as_deref(), h.end.as_str());
        match por_periodo.get(&clave) {
            Some(p) if (&p.filed, &p.accn) >= (&h.filed, &h.accn) => {}
            _ => {
                por_periodo.insert(clave, h);
            }
        }
    }
    let mut v: Vec<_> = por_periodo.into_values().collect();
    v.sort_by(|a, b| (&a.end, &a.start).cmp(&(&b.end, &b.start)));
    v
}

fn periodo(f: &Fundamentales, inicio: &str, fin: &str, formato: &str) -> Option<usize> {
    let dias = (NaiveDate::parse_from_str(fin, formato).ok()? - NaiveDate::parse_from_str(inicio, formato).ok()?)
        .num_days();
    f.periodos.iter().position(|p| dias >= p.min_dias && dias <= p.max_dias)
}

// Tabla ancha: una fila por (fecha de cierre, período) con las métricas de la configuración.
// Un dato ausente queda vacío; nunca se rellena ni se deriva.
fn fundamentales(simbolo: &str, cik: u64, datos: &CompanyFacts, cfg: &Config, corte: &str) -> (String, usize) {
    let f = &cfg.fundamentales;
    let mut flujos: BTreeMap<(String, usize), Vec<Option<String>>> = BTreeMap::new();
    let mut saldos: HashMap<String, Vec<Option<String>>> = HashMap::new();
    for (m, metrica) in f.metricas.iter().enumerate() {
        for concepto in &metrica.conceptos {
            let Some(hechos) = datos
                .facts
                .get(&metrica.taxonomia)
                .and_then(|t| t.get(concepto))
                .and_then(|c| c.units.get(&metrica.unidad))
            else {
                continue;
            };
            for h in ultimos(hechos, &cfg.sec.formularios, corte) {
                let celdas = match (metrica.tipo, &h.start) {
                    (Tipo::Flujo, Some(inicio)) => {
                        let Some(p) = periodo(f, inicio, &h.end, &cfg.general.formato_fecha) else { continue };
                        flujos.entry((h.end.clone(), p)).or_insert_with(|| vec![None; f.metricas.len()])
                    }
                    (Tipo::Saldo, None) => {
                        saldos.entry(h.end.clone()).or_insert_with(|| vec![None; f.metricas.len()])
                    }
                    _ => continue,
                };
                if celdas[m].is_none() {
                    celdas[m] = Some(h.val.to_string());
                }
            }
        }
    }

    // Los períodos que terminan antes del corte quedarían incompletos: sus informes originales no se descargan.
    let mut salida = String::new();
    let mut n = 0;
    for ((fin, p), celdas) in &flujos {
        if fin.as_str() < corte {
            continue;
        }
        n += 1;
        let _ = write!(salida, "{simbolo},{cik},{fin},{}", f.periodos[*p].nombre);
        for (m, metrica) in f.metricas.iter().enumerate() {
            let v = match metrica.tipo {
                Tipo::Flujo => celdas[m].as_deref(),
                Tipo::Saldo => saldos.get(fin).and_then(|s| s[m].as_deref()),
            };
            let _ = write!(salida, ",{}", v.unwrap_or(""));
        }
        salida.push('\n');
    }
    (salida, n)
}

struct Salida {
    largo: String,
    n_largo: usize,
    fund: String,
    n_fund: usize,
}

fn procesar(sec: &ClienteSec, cfg: &Config, simbolo: &str, cik: u64, corte: &str) -> Resultado<Salida> {
    let url = cfg.sec.url_companyfacts.replace("{cik}", &format!("{cik:010}"));
    let datos: CompanyFacts = sec.json(&url)?;
    let (largo, n_largo) = filas(simbolo, cik, &datos, &cfg.sec.formularios, corte);
    let (fund, n_fund) = fundamentales(simbolo, cik, &datos, cfg, corte);
    Ok(Salida { largo, n_largo, fund, n_fund })
}

// Valores que la línea de comandos puede sobrescribir respecto a la configuración.
struct Opciones {
    anios: u32,
    limite: Option<usize>,
    salida: PathBuf,
    simbolos: Option<Vec<String>>,
}

impl Opciones {
    fn desde_args(cfg: &Config, args: Vec<String>) -> Resultado<Opciones> {
        let mut o = Opciones {
            anios: cfg.sec.anios,
            limite: None,
            salida: PathBuf::from(&cfg.sec.salida),
            simbolos: None,
        };
        let mut args = args.into_iter();
        while let Some(clave) = args.next() {
            let valor = args.next().ok_or_else(|| format!("falta el valor de {clave}"))?;
            match clave.as_str() {
                "--anios" => o.anios = valor.parse()?,
                "--limite" => o.limite = Some(valor.parse()?),
                "--salida" => o.salida = valor.into(),
                "--simbolos" => {
                    o.simbolos = Some(valor.split(',').map(|s| s.trim().to_uppercase()).collect())
                }
                _ => return Err(format!("argumento desconocido: {clave}").into()),
            }
        }
        Ok(o)
    }
}

fn main() -> Resultado<()> {
    let inicio = Instant::now();
    let (cfg, args) = cargar_config()?;
    let cfg = Arc::new(cfg);
    let opciones = Opciones::desde_args(&cfg, args)?;
    let sec = Arc::new(ClienteSec {
        cliente: Client::builder()
            .user_agent(&cfg.sec.user_agent)
            .timeout(Duration::from_secs(cfg.sec.timeout_s))
            .build()?,
        siguiente: Mutex::new(Instant::now()),
        intervalo: Duration::from_millis(cfg.sec.intervalo_ms),
        reintentos: cfg.sec.reintentos,
        espera_reintento: Duration::from_millis(cfg.sec.espera_reintento_ms),
    });

    // La lista del S&P 500 se pide con un cliente aparte para no enviar el agente de la SEC a GitHub.
    let mut simbolos = match opciones.simbolos {
        Some(s) => s,
        None => obtener_simbolos(&Client::new(), &cfg.general.url_constituyentes)?,
    };
    if let Some(n) = opciones.limite {
        simbolos.truncate(n);
    }

    let tickers: HashMap<String, EntradaTicker> = sec.json(&cfg.sec.url_tickers)?;
    let ciks: HashMap<String, u64> =
        tickers.into_values().map(|e| (e.ticker.to_uppercase(), e.cik_str)).collect();

    let corte = Utc::now()
        .date_naive()
        .checked_sub_months(Months::new(12 * opciones.anios))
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
    let mut escritor = BufWriter::with_capacity(1 << 20, File::create(&opciones.salida)?);
    escritor.write_all(b"Symbol,CIK,Taxonomy,Concept,Unit,Start,End,Value,Form,FY,FP,Filed,Accession,Frame\n")?;
    let mut escritor_f = BufWriter::new(File::create(&cfg.fundamentales.salida)?);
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
                    println!("[{proximo}/{total}] {simbolo}: {} filas, {} períodos", s.n_largo, s.n_fund);
                }
                Err(e) => {
                    println!("[{proximo}/{total}] {simbolo}: error: {e}");
                    errores.push(format!("{simbolo}: {e}"));
                }
            }
        }
    }
    escritor.flush()?;
    escritor_f.flush()?;
    for h in hilos {
        let _ = h.join();
    }

    println!(
        "{filas_total} filas de {} símbolos guardadas en {}",
        total - errores.len(),
        opciones.salida.display()
    );
    println!("{fund_total} períodos guardados en {}", cfg.fundamentales.salida);
    if !sin_cik.is_empty() {
        println!("Sin CIK en la SEC ({}): {}", sin_cik.len(), sin_cik.join(", "));
    }
    if !errores.is_empty() {
        println!("Errores ({}):", errores.len());
        for e in &errores {
            println!("  {e}");
        }
    }
    let seg = inicio.elapsed().as_secs_f64();
    println!("Tiempo total: {}m {:.1}s", (seg / 60.0) as u64, seg % 60.0);
    Ok(())
}
