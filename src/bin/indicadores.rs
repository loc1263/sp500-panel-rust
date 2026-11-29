// Calcula indicadores fundamentales, de valoración y de precio a partir de los CSV ya descargados.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::Instant;

use chrono::{Days, Months, NaiveDate};
use sp500_precios::{cargar_config, Config, Resultado};

#[derive(Clone, Copy)]
enum Fmt {
    Monto,
    Ratio,
}

type Valores = HashMap<&'static str, f64>;

// Columnas de sp500_indicadores.csv, en orden. Los montos van en USD.
const COLUMNAS: &[(&str, Fmt)] = &[
    ("Revenue_Q", Fmt::Monto),
    ("GrossProfit_Q", Fmt::Monto),
    ("OperatingIncome_Q", Fmt::Monto),
    ("NetIncome_Q", Fmt::Monto),
    ("OperatingCashFlow_Q", Fmt::Monto),
    ("FCF_Q", Fmt::Monto),
    ("Revenue_TTM", Fmt::Monto),
    ("GrossProfit_TTM", Fmt::Monto),
    ("OperatingIncome_TTM", Fmt::Monto),
    ("EBITDA_TTM", Fmt::Monto),
    ("NetIncome_TTM", Fmt::Monto),
    ("OperatingCashFlow_TTM", Fmt::Monto),
    ("CapEx_TTM", Fmt::Monto),
    ("FCF_TTM", Fmt::Monto),
    ("DividendsPaid_TTM", Fmt::Monto),
    ("ShareRepurchases_TTM", Fmt::Monto),
    ("NetDebt", Fmt::Monto),
    ("GrossMargin", Fmt::Ratio),
    ("OperatingMargin", Fmt::Ratio),
    ("EBITDAMargin", Fmt::Ratio),
    ("NetMargin", Fmt::Ratio),
    ("FCFMargin", Fmt::Ratio),
    ("ROE", Fmt::Ratio),
    ("ROA", Fmt::Ratio),
    ("AssetTurnover", Fmt::Ratio),
    ("CurrentRatio", Fmt::Ratio),
    ("DebtToEquity", Fmt::Ratio),
    ("LiabilitiesToAssets", Fmt::Ratio),
    ("NetDebtToEBITDA", Fmt::Ratio),
    ("InterestCoverage", Fmt::Ratio),
    ("EffectiveTaxRate", Fmt::Ratio),
    ("Revenue_YoY", Fmt::Ratio),
    ("OperatingIncome_YoY", Fmt::Ratio),
    ("NetIncome_YoY", Fmt::Ratio),
];

// Columnas de sp500_fundamentales.csv que este programa necesita.
const REQUERIDAS: &[&str] = &[
    "Revenue", "GrossProfit", "OperatingIncome", "NetIncome", "DepreciationAmortization",
    "OperatingCashFlow", "CapEx", "DividendsPaid", "ShareRepurchases", "InterestExpense",
    "IncomeTax", "PretaxIncome", "TotalAssets", "CurrentAssets", "CurrentLiabilities",
    "TotalLiabilities", "LongTermDebt", "Cash", "StockholdersEquity",
];

// Solo si el denominador es positivo; con denominador nulo o negativo el ratio no tiene sentido.
fn ratio(n: Option<f64>, d: Option<f64>) -> Option<f64> {
    match (n, d) {
        (Some(n), Some(d)) if d > 0.0 => Some(n / d),
        _ => None,
    }
}

fn variacion(actual: Option<f64>, previo: Option<f64>) -> Option<f64> {
    match (actual, previo) {
        (Some(a), Some(p)) if p > 0.0 => Some(a / p - 1.0),
        _ => None,
    }
}

fn poner(v: &mut Valores, clave: &'static str, x: Option<f64>) {
    if let Some(x) = x.filter(|x| x.is_finite()) {
        v.insert(clave, x);
    }
}

fn escribir(linea: &mut String, x: Option<f64>, fmt: Fmt, decimales: usize) {
    linea.push(',');
    if let Some(x) = x {
        let _ = match fmt {
            Fmt::Monto => write!(linea, "{x:.0}"),
            Fmt::Ratio => write!(linea, "{x:.decimales$}"),
        };
    }
}

fn leer_csv(ruta: &str) -> Resultado<csv::Reader<File>> {
    csv::Reader::from_path(ruta).map_err(|e| format!("no se pudo leer {ruta}: {e}").into())
}

fn fecha(texto: &str, formato: &str) -> Resultado<NaiveDate> {
    NaiveDate::parse_from_str(texto, formato).map_err(|e| format!("fecha inválida '{texto}': {e}").into())
}

struct FilaF {
    fin: NaiveDate,
    tipo: String,
    v: Vec<Option<f64>>,
}

struct PeriodoFiscal {
    fin: NaiveDate,
    nombre: String,
    v: Valores,
}

// Lee sec_fundamentales.csv agrupado por símbolo, en el orden del archivo.
fn leer_fundamentales(cfg: &Config) -> Resultado<(HashMap<String, usize>, Vec<(String, Vec<FilaF>)>)> {
    let mut lector = leer_csv(&cfg.fundamentales.salida)?;
    let col: HashMap<String, usize> =
        lector.headers()?.iter().enumerate().map(|(i, h)| (h.to_string(), i)).collect();
    for n in REQUERIDAS {
        if !col.contains_key(*n) {
            return Err(format!("falta la columna {n} en {}", cfg.fundamentales.salida).into());
        }
    }
    let mut grupos: Vec<(String, Vec<FilaF>)> = Vec::new();
    for r in lector.records() {
        let r = r?;
        let fila = FilaF {
            fin: fecha(&r[2], &cfg.general.formato_fecha)?,
            tipo: r[3].to_string(),
            v: r.iter().enumerate().map(|(i, x)| if i >= 4 { x.parse().ok() } else { None }).collect(),
        };
        match grupos.last_mut() {
            Some((s, filas)) if s == &r[0] => filas.push(fila),
            _ => grupos.push((r[0].to_string(), vec![fila])),
        }
    }
    Ok((col, grupos))
}

// Ubica cada trimestre fiscal respecto del cierre del año fiscal y calcula trimestrales, TTM y ratios.
// Todo se obtiene de los acumulados reportados (Q, 6M, 9M, FY): trimestre = acumulado − acumulado anterior,
// TTM = FY previo − acumulado previo + acumulado actual.
fn calcular(cfg: &Config, col: &HashMap<String, usize>, filas: &[FilaF]) -> Vec<PeriodoFiscal> {
    let ind = &cfg.indicadores;
    let pos = &ind.posiciones;
    let ultimo = pos.len() - 1;
    let m = |n: &str| col[n];

    let mut cierres: Vec<NaiveDate> =
        filas.iter().filter(|f| f.tipo == pos[ultimo].periodo).map(|f| f.fin).collect();
    cierres.sort();
    cierres.dedup();
    let Some(&ultimo_cierre) = cierres.last() else { return Vec::new() };
    // Un año fiscal más, sin cierre aún, para ubicar los trimestres ya reportados.
    let mut anclas = cierres.clone();
    anclas.push(ultimo_cierre + Days::new(ind.dias_anio as u64));

    let ancla: Vec<Vec<Option<&FilaF>>> = anclas
        .iter()
        .map(|&e| {
            (0..pos.len())
                .map(|p| {
                    let objetivo = e - Days::new(pos[p].dias_antes as u64);
                    filas
                        .iter()
                        .filter(|f| f.tipo == pos[p].periodo)
                        .map(|f| ((f.fin - objetivo).num_days().abs(), f))
                        .filter(|(d, _)| *d <= ind.tolerancia_dias)
                        .min_by_key(|(d, _)| *d)
                        .map(|(_, f)| f)
                })
                .collect()
        })
        .collect();

    // Año fiscal inmediatamente anterior, solo si es contiguo.
    let previa = |i: usize| -> Option<usize> {
        let j = i.checked_sub(1)?;
        ((anclas[i] - anclas[j]).num_days() - ind.dias_anio).abs().le(&ind.tolerancia_dias).then_some(j)
    };
    let ytd = |i: usize, p: usize, c: usize| -> Option<f64> { ancla[i][p].and_then(|f| f.v[c]) };
    // Q2 y Q3 usan el dato trimestral reportado si existe; si no, la diferencia de acumulados.
    // Así una reexpresión entre informes no distorsiona los estados de resultados.
    let trim = |i: usize, p: usize, c: usize| -> Option<f64> {
        if p == 0 {
            return ytd(i, p, c);
        }
        if p < ultimo {
            let reportado = ancla[i][p].and_then(|f| {
                filas.iter().find(|x| x.tipo == pos[0].periodo && x.fin == f.fin).and_then(|x| x.v[c])
            });
            if reportado.is_some() {
                return reportado;
            }
        }
        Some(ytd(i, p, c)? - ytd(i, p - 1, c)?)
    };
    let ttm = |i: usize, p: usize, c: usize| -> Option<f64> {
        if p == ultimo {
            ytd(i, p, c)
        } else {
            let j = previa(i)?;
            Some(ytd(j, ultimo, c)? - ytd(j, p, c)? + ytd(i, p, c)?)
        }
    };

    let mut salida = Vec::new();
    for i in 0..anclas.len() {
        for p in 0..pos.len() {
            let Some(f) = ancla[i][p] else { continue };
            let mut v = Valores::new();
            let j = previa(i);

            let ingresos_q = trim(i, p, m("Revenue"));
            let utilidad_op_q = trim(i, p, m("OperatingIncome"));
            let utilidad_q = trim(i, p, m("NetIncome"));
            let flujo_q = trim(i, p, m("OperatingCashFlow"));
            poner(&mut v, "Revenue_Q", ingresos_q);
            poner(&mut v, "GrossProfit_Q", trim(i, p, m("GrossProfit")));
            poner(&mut v, "OperatingIncome_Q", utilidad_op_q);
            poner(&mut v, "NetIncome_Q", utilidad_q);
            poner(&mut v, "OperatingCashFlow_Q", flujo_q);
            poner(&mut v, "FCF_Q", flujo_q.zip(trim(i, p, m("CapEx"))).map(|(o, c)| o - c));

            let ingresos = ttm(i, p, m("Revenue"));
            let bruta = ttm(i, p, m("GrossProfit"));
            let utilidad_op = ttm(i, p, m("OperatingIncome"));
            let ebitda = utilidad_op.zip(ttm(i, p, m("DepreciationAmortization"))).map(|(o, d)| o + d);
            let utilidad = ttm(i, p, m("NetIncome"));
            let flujo = ttm(i, p, m("OperatingCashFlow"));
            let capex = ttm(i, p, m("CapEx"));
            let fcf = flujo.zip(capex).map(|(o, c)| o - c);
            poner(&mut v, "Revenue_TTM", ingresos);
            poner(&mut v, "GrossProfit_TTM", bruta);
            poner(&mut v, "OperatingIncome_TTM", utilidad_op);
            poner(&mut v, "EBITDA_TTM", ebitda);
            poner(&mut v, "NetIncome_TTM", utilidad);
            poner(&mut v, "OperatingCashFlow_TTM", flujo);
            poner(&mut v, "CapEx_TTM", capex);
            poner(&mut v, "FCF_TTM", fcf);
            poner(&mut v, "DividendsPaid_TTM", ttm(i, p, m("DividendsPaid")));
            poner(&mut v, "ShareRepurchases_TTM", ttm(i, p, m("ShareRepurchases")));

            let activos = f.v[m("TotalAssets")];
            let patrimonio = f.v[m("StockholdersEquity")];
            let deuda = f.v[m("LongTermDebt")];
            let efectivo = f.v[m("Cash")];
            let deuda_neta = deuda.zip(efectivo).map(|(d, e)| d - e);
            poner(&mut v, "NetDebt", deuda_neta);
            poner(&mut v, "GrossMargin", ratio(bruta, ingresos));
            poner(&mut v, "OperatingMargin", ratio(utilidad_op, ingresos));
            poner(&mut v, "EBITDAMargin", ratio(ebitda, ingresos));
            poner(&mut v, "NetMargin", ratio(utilidad, ingresos));
            poner(&mut v, "FCFMargin", ratio(fcf, ingresos));
            poner(&mut v, "ROE", ratio(utilidad, patrimonio));
            poner(&mut v, "ROA", ratio(utilidad, activos));
            poner(&mut v, "AssetTurnover", ratio(ingresos, activos));
            poner(&mut v, "CurrentRatio", ratio(f.v[m("CurrentAssets")], f.v[m("CurrentLiabilities")]));
            poner(&mut v, "DebtToEquity", ratio(deuda, patrimonio));
            poner(&mut v, "LiabilitiesToAssets", ratio(f.v[m("TotalLiabilities")], activos));
            poner(&mut v, "NetDebtToEBITDA", ratio(deuda_neta, ebitda));
            poner(&mut v, "InterestCoverage", ratio(utilidad_op, ttm(i, p, m("InterestExpense"))));
            poner(&mut v, "EffectiveTaxRate", ratio(ttm(i, p, m("IncomeTax")), ttm(i, p, m("PretaxIncome"))));
            if let Some(j) = j {
                poner(&mut v, "Revenue_YoY", variacion(ingresos_q, trim(j, p, m("Revenue"))));
                poner(&mut v, "OperatingIncome_YoY", variacion(utilidad_op_q, trim(j, p, m("OperatingIncome"))));
                poner(&mut v, "NetIncome_YoY", variacion(utilidad_q, trim(j, p, m("NetIncome"))));
            }
            salida.push(PeriodoFiscal { fin: f.fin, nombre: format!("Q{}", p + 1), v });
        }
    }
    salida
}

struct Precios {
    fechas: Vec<NaiveDate>,
    close: Vec<f64>,
    adj: Vec<f64>,
}

fn leer_precios(cfg: &Config) -> Resultado<HashMap<String, Precios>> {
    let mut mapa: HashMap<String, Precios> = HashMap::new();
    for r in leer_csv(&cfg.precios.salida)?.records() {
        let r = r?;
        let (Ok(close), Ok(adj)) = (r[5].parse::<f64>(), r[6].parse::<f64>()) else { continue };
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

// Factor acumulado de los splits en (desde, hasta].
fn factor_splits(splits: Option<&Vec<(NaiveDate, f64)>>, desde: NaiveDate, hasta: NaiveDate) -> f64 {
    splits.map_or(1.0, |s| s.iter().filter(|(d, _)| *d > desde && *d <= hasta).map(|(_, r)| r).product())
}

fn leer_splits(cfg: &Config) -> Resultado<HashMap<String, Vec<(NaiveDate, f64)>>> {
    let mut mapa: HashMap<String, Vec<(NaiveDate, f64)>> = HashMap::new();
    for r in leer_csv(&cfg.precios.salida_splits)?.records() {
        let r = r?;
        let (Ok(n), Ok(d)) = (r[2].parse::<f64>(), r[3].parse::<f64>()) else { continue };
        mapa.entry(r[0].to_string()).or_default().push((fecha(&r[1], &cfg.general.formato_fecha)?, n / d));
    }
    Ok(mapa)
}

struct Portada {
    fin: NaiveDate,
    presentado: NaiveDate,
    accession: String,
    valor: f64,
}

// Acciones en circulación: de la portada del informe (dei) y del balance (us-gaap) para verificar.
fn leer_acciones(
    cfg: &Config,
) -> Resultado<(HashMap<String, Vec<Portada>>, HashMap<(String, String), Vec<(NaiveDate, f64)>>)> {
    let mut portadas: HashMap<String, Vec<Portada>> = HashMap::new();
    let mut balances: HashMap<(String, String), Vec<(NaiveDate, f64)>> = HashMap::new();
    let mut lector = leer_csv(&cfg.sec.salida)?;
    let mut r = csv::ByteRecord::new();
    while lector.read_byte_record(&mut r)? {
        let concepto = r.get(3).unwrap_or_default();
        let es_portada = concepto == b"EntityCommonStockSharesOutstanding";
        if !es_portada && concepto != b"CommonStockSharesOutstanding" {
            continue;
        }
        let campo = |i: usize| std::str::from_utf8(r.get(i).unwrap_or_default()).unwrap_or_default();
        if campo(4) != "shares" || (!es_portada && !campo(5).is_empty()) {
            continue;
        }
        let (Ok(fin), Ok(valor)) = (fecha(campo(6), &cfg.general.formato_fecha), campo(7).parse::<f64>()) else {
            continue;
        };
        let simbolo = campo(0).to_string();
        let accession = campo(12).to_string();
        if es_portada {
            let presentado = fecha(campo(11), &cfg.general.formato_fecha)?;
            portadas.entry(simbolo).or_default().push(Portada { fin, presentado, accession, valor });
        } else {
            balances.entry((simbolo, accession)).or_default().push((fin, valor));
        }
    }
    Ok((portadas, balances))
}

// Suma los valores distintos (una por clase de acción) y descarta repeticiones.
fn suma_distinta(mut valores: Vec<f64>) -> f64 {
    valores.sort_by(|a, b| a.total_cmp(b));
    valores.dedup();
    valores.iter().sum()
}

// Acciones de la portada del informe más reciente, su fecha de presentación y las del balance del mismo informe.
fn acciones_recientes(
    portadas: Option<&Vec<Portada>>,
    balances: &HashMap<(String, String), Vec<(NaiveDate, f64)>>,
    simbolo: &str,
) -> Option<(f64, NaiveDate, Option<f64>)> {
    let p = portadas?;
    let mejor = p.iter().max_by(|a, b| (a.fin, a.presentado, &a.accession).cmp(&(b.fin, b.presentado, &b.accession)))?;
    let total = suma_distinta(
        p.iter().filter(|c| c.fin == mejor.fin && c.accession == mejor.accession).map(|c| c.valor).collect(),
    );
    let balance = balances.get(&(simbolo.to_string(), mejor.accession.clone())).and_then(|b| {
        let fin = b.iter().map(|x| x.0).max()?;
        Some(suma_distinta(b.iter().filter(|x| x.0 == fin).map(|x| x.1).collect()))
    });
    Some((total, mejor.presentado, balance))
}

fn estadisticas_precio(cfg: &Config, s: &Precios) -> Vec<(String, Option<f64>, Fmt)> {
    let ind = &cfg.indicadores;
    let n = s.fechas.len();
    let ultima = s.fechas[n - 1];
    let mut campos = Vec::new();
    for &h in &ind.horizontes_meses {
        let objetivo = ultima - Months::new(h);
        let k = s.fechas.partition_point(|d| *d <= objetivo);
        // Si la historia empieza unos días después del objetivo se usa el primer dato.
        let i = if k > 0 {
            Some(k - 1)
        } else {
            ((s.fechas[0] - objetivo).num_days() <= ind.tolerancia_dias).then_some(0)
        };
        campos.push((format!("Return_{h}M"), i.map(|i| s.adj[n - 1] / s.adj[i] - 1.0), Fmt::Ratio));
    }
    let ventana = ind.dias_bolsa_anio;
    let volatilidad = (n > ventana).then(|| {
        let r: Vec<f64> = (n - ventana..n).map(|i| (s.adj[i] / s.adj[i - 1]).ln()).collect();
        let media = r.iter().sum::<f64>() / r.len() as f64;
        let var = r.iter().map(|x| (x - media).powi(2)).sum::<f64>() / (r.len() - 1) as f64;
        var.sqrt() * (ventana as f64).sqrt()
    });
    let mut maximo = f64::MIN;
    let mut caida = 0.0_f64;
    for &x in &s.adj {
        maximo = maximo.max(x);
        caida = caida.min(x / maximo - 1.0);
    }
    let anio = &s.close[n.saturating_sub(ventana)..];
    let alto = anio.iter().cloned().fold(f64::MIN, f64::max);
    let bajo = anio.iter().cloned().fold(f64::MAX, f64::min);
    campos.push(("Volatility_1Y".into(), volatilidad, Fmt::Ratio));
    campos.push(("MaxDrawdown".into(), Some(caida), Fmt::Ratio));
    campos.push(("High52w".into(), Some(alto), Fmt::Ratio));
    campos.push(("Low52w".into(), Some(bajo), Fmt::Ratio));
    campos.push(("PctFromHigh52w".into(), Some(s.close[n - 1] / alto - 1.0), Fmt::Ratio));
    campos.push(("PctFromLow52w".into(), Some(s.close[n - 1] / bajo - 1.0), Fmt::Ratio));
    campos
}

fn main() -> Resultado<()> {
    let inicio = Instant::now();
    let (cfg, _) = cargar_config()?;
    let ind = &cfg.indicadores;

    let (col, grupos) = leer_fundamentales(&cfg)?;
    let precios = leer_precios(&cfg)?;
    let splits = leer_splits(&cfg)?;
    let (portadas, balances) = leer_acciones(&cfg)?;

    let mut escritor = BufWriter::new(File::create(&ind.salida)?);
    let nombres: Vec<&str> = COLUMNAS.iter().map(|c| c.0).collect();
    writeln!(escritor, "Symbol,PeriodEnd,FiscalPeriod,{}", nombres.join(","))?;
    let mut valoraciones: Vec<(String, Vec<String>, Vec<(String, Option<f64>, Fmt)>)> = Vec::new();
    let mut n_periodos = 0;

    for (simbolo, filas) in &grupos {
        let periodos = calcular(&cfg, &col, filas);
        for p in &periodos {
            let mut linea = format!("{simbolo},{},{}", p.fin.format(&cfg.general.formato_fecha), p.nombre);
            for (nombre, fmt) in COLUMNAS {
                escribir(&mut linea, p.v.get(nombre).copied(), *fmt, ind.decimales);
            }
            writeln!(escritor, "{linea}")?;
        }
        n_periodos += periodos.len();

        // Valoración con el último período disponible y el precio más reciente.
        let Some(ultimo) = periodos.last() else { continue };
        let Some(serie) = precios.get(simbolo) else { continue };
        let n = serie.fechas.len();
        let (fecha_precio, precio) = (serie.fechas[n - 1], serie.close[n - 1]);

        // El precio está ajustado por splits; las acciones, a la fecha de su informe: se llevan a la base actual.
        let mut bandera = "sin_acciones";
        let mut acciones = None;
        if let Some((cobertura, presentado, balance)) =
            acciones_recientes(portadas.get(simbolo), &balances, simbolo)
        {
            let ajustadas = cobertura * factor_splits(splits.get(simbolo), presentado, fecha_precio);
            match balance {
                Some(b) if (cobertura / b - 1.0).abs() > ind.tolerancia_acciones => bandera = "inconsistente",
                Some(_) => {
                    bandera = "ok";
                    acciones = Some(ajustadas);
                }
                None => {
                    bandera = "sin_verificar";
                    acciones = Some(ajustadas);
                }
            }
        }
        let cap = acciones.map(|a| a * precio);
        let g = |k: &str| ultimo.v.get(k).copied();
        let ev = cap.zip(g("NetDebt")).map(|(c, d)| c + d);

        let mut campos: Vec<(String, Option<f64>, Fmt)> = vec![
            ("Price".into(), Some(precio), Fmt::Ratio),
            ("Shares".into(), acciones, Fmt::Monto),
            ("MarketCap".into(), cap, Fmt::Monto),
            ("PE".into(), ratio(cap, g("NetIncome_TTM")), Fmt::Ratio),
            ("PS".into(), ratio(cap, g("Revenue_TTM")), Fmt::Ratio),
            ("PB".into(), ratio(cap, ultimo_patrimonio(&col, filas, ultimo.fin)), Fmt::Ratio),
            ("EV_Simplified".into(), ev, Fmt::Monto),
            ("EV_EBITDA".into(), ratio(ev, g("EBITDA_TTM")), Fmt::Ratio),
            ("FCFYield".into(), ratio(g("FCF_TTM"), cap), Fmt::Ratio),
            ("DividendYield".into(), ratio(g("DividendsPaid_TTM"), cap), Fmt::Ratio),
            ("BuybackYield".into(), ratio(g("ShareRepurchases_TTM"), cap), Fmt::Ratio),
        ];
        campos.extend(estadisticas_precio(&cfg, serie));
        let cabecera = vec![
            simbolo.clone(),
            fecha_precio.format(&cfg.general.formato_fecha).to_string(),
            ultimo.fin.format(&cfg.general.formato_fecha).to_string(),
            bandera.to_string(),
        ];
        valoraciones.push((simbolo.clone(), cabecera, campos));
    }
    escritor.flush()?;

    let Some((_, _, primero)) = valoraciones.first() else {
        return Err("sin datos para la valoración".into());
    };
    let mut escritor_v = BufWriter::new(File::create(&ind.salida_valoracion)?);
    let nombres_v: Vec<&str> = primero.iter().map(|c| c.0.as_str()).collect();
    writeln!(escritor_v, "Symbol,PriceDate,PeriodEnd,SharesCheck,{}", nombres_v.join(","))?;
    for (_, cabecera, campos) in &valoraciones {
        let mut linea = cabecera.join(",");
        for (_, x, fmt) in campos {
            escribir(&mut linea, *x, *fmt, ind.decimales);
        }
        writeln!(escritor_v, "{linea}")?;
    }
    escritor_v.flush()?;

    println!("{n_periodos} períodos de {} símbolos guardados en {}", grupos.len(), ind.salida);
    println!("{} valoraciones guardadas en {}", valoraciones.len(), ind.salida_valoracion);
    let seg = inicio.elapsed().as_secs_f64();
    println!("Tiempo total: {}m {:.1}s", (seg / 60.0) as u64, seg % 60.0);
    Ok(())
}

// Patrimonio de la fila de fundamentales con la fecha de cierre dada (cualquier tipo de período).
fn ultimo_patrimonio(col: &HashMap<String, usize>, filas: &[FilaF], fin: NaiveDate) -> Option<f64> {
    filas.iter().filter(|f| f.fin == fin).find_map(|f| f.v[col["StockholdersEquity"]])
}
