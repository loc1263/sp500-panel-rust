// Trimestres fiscales, TTM, márgenes, retornos, apalancamiento y crecimiento por empresa.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;

use chrono::{Datelike, Days, NaiveDate};

use super::lectura::FilaF;
use super::{Fmt, Valores, ratio, variacion};
use crate::config::Config;

// Columnas de sp500_indicadores.csv, en orden. Los montos van en USD.
pub const COLUMNAS: &[(&str, Fmt)] = &[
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
    ("TotalDebt", Fmt::Monto),
    ("NetDebt", Fmt::Monto),
    ("GrossMargin", Fmt::Ratio),
    ("OperatingMargin", Fmt::Ratio),
    ("EBITDAMargin", Fmt::Ratio),
    ("NetMargin", Fmt::Ratio),
    ("PretaxMargin", Fmt::Ratio),
    ("FCFMargin", Fmt::Ratio),
    ("ROE", Fmt::Ratio),
    ("ROA", Fmt::Ratio),
    ("AssetTurnover", Fmt::Ratio),
    ("CurrentRatio", Fmt::Ratio),
    ("DebtToEquity", Fmt::Ratio),
    ("LiabilitiesToAssets", Fmt::Ratio),
    ("EquityToAssets", Fmt::Ratio),
    ("NetDebtToEBITDA", Fmt::Ratio),
    ("InterestCoverage", Fmt::Ratio),
    ("EffectiveTaxRate", Fmt::Ratio),
    ("Revenue_YoY", Fmt::Ratio),
    ("OperatingIncome_YoY", Fmt::Ratio),
    ("NetIncome_YoY", Fmt::Ratio),
];

pub fn poner(v: &mut Valores, clave: &'static str, x: Option<f64>) {
    if let Some(x) = x.filter(|x| x.is_finite()) {
        v.insert(clave, x);
    }
}

pub struct PeriodoFiscal {
    pub fin: NaiveDate,
    pub nombre: String,
    pub v: Valores,
}

// Fechas de cierre del año fiscal. Algunas empresas (p. ej. Amazon) presentan en cada 10-Q flujos de 12 meses
// móviles, que aparecen como períodos anuales en fechas que no son de cierre: se conservan solo los que caen
// en el cierre más frecuente (con un margen de `tolerancia` días), y a igualdad el más reciente.
fn cierres_fiscales(mut fechas: Vec<NaiveDate>, tolerancia: i64) -> Vec<NaiveDate> {
    fechas.sort();
    fechas.dedup();
    let cerca = |a: &NaiveDate, b: &NaiveDate| {
        let d = (a.ordinal0() as i64 - b.ordinal0() as i64).abs();
        d.min(366 - d) <= tolerancia
    };
    let Some(habitual) = fechas
        .iter()
        .copied()
        .max_by_key(|f| (fechas.iter().filter(|g| cerca(f, g)).count(), *f))
    else {
        return fechas;
    };
    fechas.retain(|g| cerca(&habitual, g));
    fechas
}

// Ubica cada trimestre fiscal respecto del cierre del año fiscal y calcula trimestrales, TTM y ratios.
// Todo se obtiene de los acumulados reportados (Q, 6M, 9M, FY): trimestre = acumulado − acumulado anterior,
// TTM = FY previo − acumulado previo + acumulado actual.
pub fn calcular(cfg: &Config, col: &HashMap<String, usize>, filas: &[FilaF]) -> Vec<PeriodoFiscal> {
    let ind = &cfg.indicadores;
    let pos = &ind.posiciones;
    let ultimo = pos.len() - 1;
    let m = |n: &str| col[n];

    // Los períodos anuales con estado de resultados son los candidatos a cierre fiscal; si ninguno lo tiene
    // (datos incompletos) se consideran todos.
    let con_resultados = [
        Some(m("Revenue")),
        col.get("NetInterestIncome").copied(),
        Some(m("OperatingIncome")),
        Some(m("PretaxIncome")),
    ];
    let anuales = || filas.iter().filter(|f| f.tipo == pos[ultimo].periodo);
    let mut candidatos: Vec<NaiveDate> = anuales()
        .filter(|f| con_resultados.iter().flatten().any(|&c| f.v[c].is_some()))
        .map(|f| f.fin)
        .collect();
    if candidatos.is_empty() {
        candidatos = anuales().map(|f| f.fin).collect();
    }
    let cierres = cierres_fiscales(candidatos, ind.tolerancia_dias);
    let Some(&ultimo_cierre) = cierres.last() else {
        return Vec::new();
    };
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
        ((anclas[i] - anclas[j]).num_days() - ind.dias_anio)
            .abs()
            .le(&ind.tolerancia_dias)
            .then_some(j)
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
                filas
                    .iter()
                    .find(|x| x.tipo == pos[0].periodo && x.fin == f.fin)
                    .and_then(|x| x.v[c])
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

    let c_ing = m("Revenue");
    let c_intereses = col.get("NetInterestIncome").copied();
    let c_no_intereses = col.get("NoninterestIncome").copied();
    let ing_trim = |i: usize, p: usize| {
        trim(i, p, c_ing).or_else(|| Some(trim(i, p, c_intereses?)? + trim(i, p, c_no_intereses?)?))
    };
    let ing_ttm =
        |i: usize, p: usize| ttm(i, p, c_ing).or_else(|| Some(ttm(i, p, c_intereses?)? + ttm(i, p, c_no_intereses?)?));

    let mut salida = Vec::new();
    // Los índices recorren varias estructuras paralelas (anclas, posiciones y las funciones de acumulados).
    #[allow(clippy::needless_range_loop)]
    for i in 0..anclas.len() {
        for p in 0..pos.len() {
            let Some(f) = ancla[i][p] else { continue };
            let mut v = Valores::new();
            let j = previa(i);

            let ingresos_q = ing_trim(i, p);
            let utilidad_op_q = trim(i, p, m("OperatingIncome"));
            let utilidad_q = trim(i, p, m("NetIncome"));
            let flujo_q = trim(i, p, m("OperatingCashFlow"));
            poner(&mut v, "Revenue_Q", ingresos_q);
            poner(&mut v, "GrossProfit_Q", trim(i, p, m("GrossProfit")));
            poner(&mut v, "OperatingIncome_Q", utilidad_op_q);
            poner(&mut v, "NetIncome_Q", utilidad_q);
            poner(&mut v, "OperatingCashFlow_Q", flujo_q);
            poner(&mut v, "FCF_Q", flujo_q.zip(trim(i, p, m("CapEx"))).map(|(o, c)| o - c));

            let ingresos = ing_ttm(i, p);
            let bruta = ttm(i, p, m("GrossProfit"));
            let utilidad_op = ttm(i, p, m("OperatingIncome"));
            let ebitda = utilidad_op
                .zip(ttm(i, p, m("DepreciationAmortization")))
                .map(|(o, d)| o + d);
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
            // Deuda total: largo plazo y porción corriente sin contarla dos veces (el concepto «total» ya la incluye)
            // más los arrendamientos financieros.
            let saldo = |nombre: &str| col.get(nombre).and_then(|&c| f.v[c]);
            let largo_plazo = match (saldo("LongTermDebtNoncurrent"), saldo("DebtCurrent")) {
                (Some(l), Some(c)) => Some(l + c),
                (l, c) => saldo("LongTermDebtTotal").or(l).or(c),
            };
            let deuda = match (largo_plazo, saldo("FinanceLeaseLiability")) {
                (None, None) => None,
                (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
            };
            let efectivo = f.v[m("Cash")];
            let deuda_neta = deuda.zip(efectivo).map(|(d, e)| d - e);
            poner(&mut v, "TotalDebt", deuda);
            poner(&mut v, "NetDebt", deuda_neta);
            poner(&mut v, "GrossMargin", ratio(bruta, ingresos));
            poner(&mut v, "OperatingMargin", ratio(utilidad_op, ingresos));
            poner(&mut v, "EBITDAMargin", ratio(ebitda, ingresos));
            poner(&mut v, "NetMargin", ratio(utilidad, ingresos));
            poner(&mut v, "FCFMargin", ratio(fcf, ingresos));
            poner(&mut v, "PretaxMargin", ratio(ttm(i, p, m("PretaxIncome")), ingresos));
            poner(&mut v, "ROE", ratio(utilidad, patrimonio));
            poner(&mut v, "ROA", ratio(utilidad, activos));
            poner(&mut v, "AssetTurnover", ratio(ingresos, activos));
            poner(
                &mut v,
                "CurrentRatio",
                ratio(f.v[m("CurrentAssets")], f.v[m("CurrentLiabilities")]),
            );
            poner(&mut v, "DebtToEquity", ratio(deuda, patrimonio));
            poner(
                &mut v,
                "LiabilitiesToAssets",
                ratio(f.v[m("TotalLiabilities")], activos),
            );
            poner(&mut v, "EquityToAssets", ratio(patrimonio, activos));
            poner(&mut v, "NetDebtToEBITDA", ratio(deuda_neta, ebitda));
            poner(
                &mut v,
                "InterestCoverage",
                ratio(utilidad_op, ttm(i, p, m("InterestExpense"))),
            );
            poner(
                &mut v,
                "EffectiveTaxRate",
                ratio(ttm(i, p, m("IncomeTax")), ttm(i, p, m("PretaxIncome"))),
            );
            if let Some(j) = j {
                poner(&mut v, "Revenue_YoY", variacion(ingresos_q, ing_trim(j, p)));
                poner(
                    &mut v,
                    "OperatingIncome_YoY",
                    variacion(utilidad_op_q, trim(j, p, m("OperatingIncome"))),
                );
                poner(
                    &mut v,
                    "NetIncome_YoY",
                    variacion(utilidad_q, trim(j, p, m("NetIncome"))),
                );
            }
            salida.push(PeriodoFiscal {
                fin: f.fin,
                nombre: format!("Q{}", p + 1),
                v,
            });
        }
    }
    salida
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOMBRES: [&str; 19] = [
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

    fn d(a: i32, m: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, dia).unwrap()
    }

    fn fila(fin: NaiveDate, tipo: &str, ingresos: f64) -> FilaF {
        let mut v = vec![None; NOMBRES.len()];
        v[0] = Some(ingresos);
        FilaF {
            fin,
            tipo: tipo.to_string(),
            v,
        }
    }

    fn valor(r: &[PeriodoFiscal], fin: NaiveDate, clave: &str) -> Option<f64> {
        r.iter().find(|p| p.fin == fin).and_then(|p| p.v.get(clave).copied())
    }

    // Dos años fiscales calendario con ingresos acumulados conocidos.
    fn resultado() -> Vec<PeriodoFiscal> {
        let cfg: Config = toml::from_str(include_str!("../../config.toml")).unwrap();
        let col: HashMap<String, usize> = NOMBRES.iter().enumerate().map(|(i, n)| (n.to_string(), i)).collect();
        let filas = vec![
            fila(d(2022, 3, 31), "Q", 90.0),
            fila(d(2022, 6, 30), "6M", 190.0),
            fila(d(2022, 9, 30), "9M", 295.0),
            fila(d(2022, 12, 31), "FY", 400.0),
            fila(d(2023, 3, 31), "Q", 100.0),
            fila(d(2023, 6, 30), "6M", 210.0),
            fila(d(2023, 9, 30), "9M", 330.0),
            fila(d(2023, 12, 31), "FY", 460.0),
        ];
        calcular(&cfg, &col, &filas)
    }

    #[test]
    fn la_deuda_total_no_cuenta_dos_veces_la_porcion_corriente() {
        let cfg: Config = toml::from_str(include_str!("../../config.toml")).unwrap();
        let extra = [
            "LongTermDebtNoncurrent",
            "LongTermDebtTotal",
            "DebtCurrent",
            "FinanceLeaseLiability",
        ];
        let col: HashMap<String, usize> = NOMBRES
            .iter()
            .chain(extra.iter())
            .enumerate()
            .map(|(i, n)| (n.to_string(), i))
            .collect();
        let deuda = |datos: &[(&str, f64)]| {
            let mut v = vec![None; col.len()];
            for (nombre, valor) in datos {
                v[col[*nombre]] = Some(*valor);
            }
            let filas = vec![FilaF {
                fin: d(2023, 12, 31),
                tipo: "FY".to_string(),
                v,
            }];
            calcular(&cfg, &col, &filas)
                .iter()
                .find_map(|p| p.v.get("TotalDebt").copied())
        };
        assert_eq!(
            deuda(&[("LongTermDebtNoncurrent", 100.0), ("DebtCurrent", 20.0)]),
            Some(120.0)
        );
        // El concepto «total» ya incluye la porción corriente.
        assert_eq!(
            deuda(&[("LongTermDebtTotal", 150.0), ("DebtCurrent", 20.0)]),
            Some(150.0)
        );
        assert_eq!(deuda(&[("LongTermDebtNoncurrent", 100.0)]), Some(100.0));
        assert_eq!(
            deuda(&[("DebtCurrent", 20.0), ("FinanceLeaseLiability", 10.0)]),
            Some(30.0)
        );
        assert_eq!(
            deuda(&[("LongTermDebtNoncurrent", 100.0), ("FinanceLeaseLiability", 10.0)]),
            Some(110.0)
        );
        assert_eq!(deuda(&[]), None);
    }

    #[test]
    fn los_flujos_de_12_meses_moviles_no_son_cierres_fiscales() {
        let fechas = vec![
            d(2023, 12, 31),
            d(2024, 12, 31),
            d(2025, 3, 31),
            d(2025, 6, 30),
            d(2025, 12, 31),
            d(2025, 9, 30),
            d(2026, 3, 31),
        ];
        assert_eq!(
            cierres_fiscales(fechas, 15),
            vec![d(2023, 12, 31), d(2024, 12, 31), d(2025, 12, 31)]
        );
        assert_eq!(
            cierres_fiscales(vec![d(2025, 9, 27), d(2026, 9, 26)], 15),
            vec![d(2025, 9, 27), d(2026, 9, 26)]
        );
        assert!(cierres_fiscales(vec![], 15).is_empty());
    }

    #[test]
    fn trimestres_derivados_de_acumulados() {
        let r = resultado();
        assert_eq!(valor(&r, d(2023, 3, 31), "Revenue_Q"), Some(100.0));
        assert_eq!(valor(&r, d(2023, 6, 30), "Revenue_Q"), Some(110.0));
        assert_eq!(valor(&r, d(2023, 9, 30), "Revenue_Q"), Some(120.0));
        assert_eq!(valor(&r, d(2023, 12, 31), "Revenue_Q"), Some(130.0));
    }

    #[test]
    fn ttm_combina_el_anio_previo_y_el_acumulado_actual() {
        let r = resultado();
        assert_eq!(valor(&r, d(2023, 9, 30), "Revenue_TTM"), Some(400.0 - 295.0 + 330.0));
        assert_eq!(valor(&r, d(2023, 12, 31), "Revenue_TTM"), Some(460.0));
        assert_eq!(valor(&r, d(2022, 12, 31), "Revenue_TTM"), Some(400.0));
    }

    #[test]
    fn sin_anio_previo_no_hay_ttm_ni_crecimiento() {
        let r = resultado();
        assert_eq!(valor(&r, d(2022, 9, 30), "Revenue_TTM"), None);
        assert_eq!(valor(&r, d(2022, 9, 30), "Revenue_YoY"), None);
    }

    #[test]
    fn crecimiento_interanual_del_trimestre() {
        let r = resultado();
        let esperado = 120.0 / (295.0 - 190.0) - 1.0;
        assert!((valor(&r, d(2023, 9, 30), "Revenue_YoY").unwrap() - esperado).abs() < 1e-12);
    }
}
