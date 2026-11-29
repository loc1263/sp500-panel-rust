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
    let dias =
        (NaiveDate::parse_from_str(fin, formato).ok()? - NaiveDate::parse_from_str(inicio, formato).ok()?).num_days();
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
                        let Some(p) = periodo(f, inicio, &h.end, &cfg.general.formato_fecha) else {
                            continue;
                        };
                        flujos
                            .entry((h.end.clone(), p))
                            .or_insert_with(|| vec![None; f.metricas.len()])
                    }
                    (Tipo::Saldo, None) => saldos
                        .entry(h.end.clone())
                        .or_insert_with(|| vec![None; f.metricas.len()]),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn hecho(start: Option<&str>, end: &str, val: serde_json::Value, form: &str, filed: &str, accn: &str) -> Hecho {
        Hecho {
            start: start.map(String::from),
            end: end.to_string(),
            val,
            accn: accn.to_string(),
            fy: None,
            fp: None,
            form: form.to_string(),
            filed: filed.to_string(),
            frame: None,
        }
    }

    #[test]
    fn ultimos_conserva_la_version_mas_reciente() {
        let formularios = vec!["10-K".to_string(), "10-Q".to_string()];
        let hechos = vec![
            hecho(Some("2023-01-01"), "2023-12-31", 100.into(), "10-K", "2024-02-01", "A1"),
            hecho(Some("2023-01-01"), "2023-12-31", 110.into(), "10-K", "2025-02-01", "A2"),
            hecho(Some("2023-01-01"), "2023-12-31", 999.into(), "8-K", "2026-01-01", "A3"),
            hecho(
                Some("2023-01-01"),
                "2023-12-31",
                "texto".into(),
                "10-K",
                "2026-01-01",
                "A4",
            ),
            hecho(Some("2020-01-01"), "2020-12-31", 1.into(), "10-K", "2021-02-01", "A5"),
        ];
        let r = ultimos(&hechos, &formularios, "2022-01-01");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].val, 110);
    }

    #[test]
    fn periodo_se_clasifica_por_duracion() {
        let cfg: Config = toml::from_str(include_str!("../../config.toml")).unwrap();
        let f = &cfg.fundamentales;
        let nombre = |ini, fin| periodo(f, ini, fin, "%Y-%m-%d").map(|i| f.periodos[i].nombre.as_str());
        assert_eq!(nombre("2023-01-01", "2023-03-31"), Some("Q"));
        assert_eq!(nombre("2023-01-01", "2023-06-30"), Some("6M"));
        assert_eq!(nombre("2023-01-01", "2023-09-30"), Some("9M"));
        assert_eq!(nombre("2023-01-01", "2023-12-31"), Some("FY"));
        assert_eq!(nombre("2023-01-01", "2023-02-15"), None);
    }
}
