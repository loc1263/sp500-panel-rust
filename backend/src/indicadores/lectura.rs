// Lectura de los CSV de entrada de los indicadores.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;
use std::fs::File;

use chrono::NaiveDate;

use crate::Resultado;
use crate::comun::opciones::Opciones;
use crate::config::Config;

// Columnas de sp500_fundamentales.csv que este programa necesita.
const REQUERIDAS: &[&str] = &[
    "Revenue",
    "GrossProfit",
    "OperatingIncome",
    "NetIncome",
    "DepreciationAmortization",
    "OperatingCashFlow",
    "CapEx",
    "DividendsPaid",
    "ShareRepurchases",
    "InterestExpense",
    "IncomeTax",
    "PretaxIncome",
    "TotalAssets",
    "CurrentAssets",
    "CurrentLiabilities",
    "TotalLiabilities",
    "LongTermDebt",
    "Cash",
    "StockholdersEquity",
];

fn leer_csv(ruta: &str) -> Resultado<csv::Reader<File>> {
    csv::Reader::from_path(ruta).map_err(|e| format!("no se pudo leer {ruta}: {e}").into())
}

pub fn fecha(texto: &str, formato: &str) -> Resultado<NaiveDate> {
    NaiveDate::parse_from_str(texto, formato).map_err(|e| format!("fecha inválida '{texto}': {e}").into())
}

pub struct FilaF {
    pub fin: NaiveDate,
    pub tipo: String,
    pub v: Vec<Option<f64>>,
}

// Lee sec_fundamentales.csv agrupado por símbolo, en el orden del archivo.
type Columnas = HashMap<String, usize>;
type Grupos = Vec<(String, Vec<FilaF>)>;

fn leer_fundamentales(cfg: &Config, ruta: &str) -> Resultado<(Columnas, Grupos)> {
    let mut lector = leer_csv(ruta)?;
    let col: HashMap<String, usize> = lector
        .headers()?
        .iter()
        .enumerate()
        .map(|(i, h)| (h.to_string(), i))
        .collect();
    for n in REQUERIDAS {
        if !col.contains_key(*n) {
            return Err(format!("falta la columna {n} en {ruta}").into());
        }
    }
    let mut grupos: Vec<(String, Vec<FilaF>)> = Vec::new();
    for r in lector.records() {
        let r = r?;
        let fila = FilaF {
            fin: fecha(&r[2], &cfg.general.formato_fecha)?,
            tipo: r[3].to_string(),
            v: r.iter()
                .enumerate()
                .map(|(i, x)| if i >= 4 { x.parse().ok() } else { None })
                .collect(),
        };
        match grupos.last_mut() {
            Some((s, filas)) if s == &r[0] => filas.push(fila),
            _ => grupos.push((r[0].to_string(), vec![fila])),
        }
    }
    Ok((col, grupos))
}

pub struct Precios {
    pub fechas: Vec<NaiveDate>,
    pub close: Vec<f64>,
    pub adj: Vec<f64>,
}

fn leer_precios(cfg: &Config, ruta: &str) -> Resultado<HashMap<String, Precios>> {
    let mut mapa: HashMap<String, Precios> = HashMap::new();
    for r in leer_csv(ruta)?.records() {
        let r = r?;
        let (Ok(close), Ok(adj)) = (r[5].parse::<f64>(), r[6].parse::<f64>()) else {
            continue;
        };
        let s = mapa.entry(r[0].to_string()).or_insert_with(|| Precios {
            fechas: Vec::new(),
            close: Vec::new(),
            adj: Vec::new(),
        });
        s.fechas.push(fecha(&r[1], &cfg.general.formato_fecha)?);
        s.close.push(close);
        s.adj.push(adj);
    }
    Ok(mapa)
}

fn leer_splits(cfg: &Config, ruta: &str) -> Resultado<HashMap<String, Vec<(NaiveDate, f64)>>> {
    let mut mapa: HashMap<String, Vec<(NaiveDate, f64)>> = HashMap::new();
    for r in leer_csv(ruta)?.records() {
        let r = r?;
        let (Ok(n), Ok(d)) = (r[2].parse::<f64>(), r[3].parse::<f64>()) else {
            continue;
        };
        mapa.entry(r[0].to_string())
            .or_default()
            .push((fecha(&r[1], &cfg.general.formato_fecha)?, n / d));
    }
    Ok(mapa)
}

pub struct Portada {
    pub fin: NaiveDate,
    pub presentado: NaiveDate,
    pub accession: String,
    pub valor: f64,
}

// Promedio ponderado de acciones diluidas de un trimestre (estado de resultados): fuente alternativa del total
// de acciones, útil cuando la portada no lo trae (varias clases de acciones) o para verificarlo.
#[derive(Clone)]
pub struct Diluidas {
    pub fin: NaiveDate,
    pub presentado: NaiveDate,
    pub accession: String,
    pub valor: f64,
}

type Acciones = (
    HashMap<String, Vec<Portada>>,
    HashMap<(String, String), Vec<(NaiveDate, f64)>>,
    HashMap<String, Diluidas>,
);

// Acciones en circulación: de la portada del informe (dei), del balance (us-gaap) y el promedio diluido.
fn leer_acciones(cfg: &Config, ruta: &str) -> Resultado<Acciones> {
    let mut portadas: HashMap<String, Vec<Portada>> = HashMap::new();
    let mut balances: HashMap<(String, String), Vec<(NaiveDate, f64)>> = HashMap::new();
    let mut diluidas: HashMap<String, Diluidas> = HashMap::new();
    // Duración de un trimestre: la del primer período fiscal configurado en [[indicadores.posiciones]].
    let trimestre = cfg
        .fundamentales
        .periodos
        .iter()
        .find(|p| p.nombre == cfg.indicadores.posiciones[0].periodo)
        .map(|p| (p.min_dias, p.max_dias))
        .ok_or("el primer período de [[indicadores.posiciones]] no existe en [[fundamentales.periodos]]")?;
    let mut lector = leer_csv(ruta)?;
    let mut r = csv::ByteRecord::new();
    while lector.read_byte_record(&mut r)? {
        let concepto = r.get(3).unwrap_or_default();
        let es_portada = concepto == b"EntityCommonStockSharesOutstanding";
        let es_diluida = concepto == b"WeightedAverageNumberOfDilutedSharesOutstanding";
        if !es_portada && !es_diluida && concepto != b"CommonStockSharesOutstanding" {
            continue;
        }
        let campo = |i: usize| std::str::from_utf8(r.get(i).unwrap_or_default()).unwrap_or_default();
        if campo(4) != "shares" || (!es_portada && !es_diluida && !campo(5).is_empty()) {
            continue;
        }
        if es_diluida {
            let formato = &cfg.general.formato_fecha;
            let (Ok(inicio), Ok(fin), Ok(valor)) = (
                fecha(campo(5), formato),
                fecha(campo(6), formato),
                campo(7).parse::<f64>(),
            ) else {
                continue;
            };
            let dias = (fin - inicio).num_days();
            if dias < trimestre.0 || dias > trimestre.1 {
                continue;
            }
            let nueva = Diluidas {
                fin,
                presentado: fecha(campo(11), formato)?,
                accession: campo(12).to_string(),
                valor,
            };
            let simbolo = campo(0).to_string();
            let reemplaza = diluidas
                .get(&simbolo)
                .is_none_or(|a| (a.fin, a.presentado, &a.accession) < (nueva.fin, nueva.presentado, &nueva.accession));
            if reemplaza {
                diluidas.insert(simbolo, nueva);
            }
            continue;
        }
        let (Ok(fin), Ok(valor)) = (fecha(campo(6), &cfg.general.formato_fecha), campo(7).parse::<f64>()) else {
            continue;
        };
        let simbolo = campo(0).to_string();
        let accession = campo(12).to_string();
        if es_portada {
            let presentado = fecha(campo(11), &cfg.general.formato_fecha)?;
            portadas.entry(simbolo).or_default().push(Portada {
                fin,
                presentado,
                accession,
                valor,
            });
        } else {
            balances.entry((simbolo, accession)).or_default().push((fin, valor));
        }
    }
    Ok((portadas, balances, diluidas))
}

pub type Splits = HashMap<String, Vec<(NaiveDate, f64)>>;
pub type Balances = HashMap<(String, String), Vec<(NaiveDate, f64)>>;

// Todos los CSV de entrada ya leídos.
pub struct Entradas {
    pub col: HashMap<String, usize>,
    pub grupos: Vec<(String, Vec<FilaF>)>,
    pub precios: HashMap<String, Precios>,
    pub splits: Splits,
    pub portadas: HashMap<String, Vec<Portada>>,
    pub balances: Balances,
    pub diluidas: HashMap<String, Diluidas>,
}

pub fn leer(cfg: &Config, o: &Opciones) -> Resultado<Entradas> {
    let (col, grupos) = leer_fundamentales(cfg, &o.ruta(&cfg.fundamentales.salida))?;
    let (portadas, balances, diluidas) = leer_acciones(cfg, &o.ruta(&cfg.sec.salida))?;
    Ok(Entradas {
        col,
        grupos,
        precios: leer_precios(cfg, &o.ruta(&cfg.precios.salida))?,
        splits: leer_splits(cfg, &o.ruta(&cfg.precios.salida_splits))?,
        portadas,
        balances,
        diluidas,
    })
}
