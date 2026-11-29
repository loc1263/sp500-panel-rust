// Tabla ancha de fundamentales por empresa y período a partir de companyfacts.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use chrono::NaiveDate;

use super::companyfacts::{CompanyFacts, Hecho};
use crate::config::{Config, Fundamentales, Tipo};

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
pub fn tabla(simbolo: &str, cik: u64, datos: &CompanyFacts, cfg: &Config, corte: &str) -> (String, usize) {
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
