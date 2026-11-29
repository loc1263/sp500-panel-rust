// Datos XBRL de companyfacts y su conversión a CSV largo.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;
use std::fmt::Write as _;

use serde::Deserialize;

// taxonomía -> concepto -> unidad -> hechos
#[derive(Deserialize)]
pub struct CompanyFacts {
    pub facts: HashMap<String, HashMap<String, Concepto>>,
}

#[derive(Deserialize)]
pub struct Concepto {
    pub units: HashMap<String, Vec<Hecho>>,
}

#[derive(Deserialize)]
pub struct Hecho {
    pub start: Option<String>,
    pub end: String,
    pub val: serde_json::Value,
    pub accn: String,
    pub fy: Option<i64>,
    pub fp: Option<String>,
    pub form: String,
    pub filed: String,
    pub frame: Option<String>,
}

// Convierte los hechos de un símbolo en filas CSV; devuelve el texto y la cantidad de filas.
pub fn filas(simbolo: &str, cik: u64, datos: &CompanyFacts, formularios: &[String], corte: &str) -> (String, usize) {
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
