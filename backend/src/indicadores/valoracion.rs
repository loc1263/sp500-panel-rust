// Valoración actual: acciones, capitalización, múltiplos y estadísticas de precio.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;

use chrono::NaiveDate;

use super::estadisticas::estadisticas;
use super::lectura::{Entradas, FilaF, Portada};
use super::periodos::PeriodoFiscal;
use super::{Fmt, ratio};
use crate::config::Config;

// Factor acumulado de todos los splits posteriores a `desde`. No hay límite superior: Yahoo ajusta los precios
// por todos sus splits, incluso uno posterior a la última barra con precio (ocurre cuando faltan los precios
// tras el split).
fn factor_splits(splits: Option<&Vec<(NaiveDate, f64)>>, desde: NaiveDate) -> f64 {
    splits.map_or(1.0, |s| s.iter().filter(|(d, _)| *d > desde).map(|(_, r)| r).product())
}

// Fuente del total de acciones, en la base actual de splits. La portada manda si algún otro dato la respalda:
// el balance (sin ajustar, de la misma presentación) o el promedio diluido. El balance a veces cuenta las
// acciones emitidas y no las en circulación, así que el promedio diluido es un segundo testigo independiente.
// `portada`: (cruda, ajustada, balance). Sin portada se usa el promedio diluido, marcado como tal.
fn decidir_acciones(
    portada: Option<(f64, f64, Option<f64>)>,
    diluidas: Option<f64>,
    tolerancia: f64,
) -> (&'static str, Option<f64>) {
    let cercanas = |a: f64, b: f64| (a / b - 1.0).abs() <= tolerancia;
    // Algunas empresas informan el promedio diluido en miles o millones de acciones aunque la unidad diga «shares»;
    // para verificar la portada también se acepta el dato reescalado (nunca se usa así como fuente única).
    let coincide_diluidas = |a: f64, d: f64| [1.0, 1e3, 1e6].iter().any(|k| cercanas(a, d * k));
    match portada {
        Some((cruda, ajustada, balance)) => {
            let con_balance = balance.map(|b| cercanas(cruda, b));
            let con_diluidas = diluidas.map(|d| coincide_diluidas(ajustada, d));
            if con_balance == Some(true) || con_diluidas == Some(true) {
                ("ok", Some(ajustada))
            } else if con_balance.is_none() && con_diluidas.is_none() {
                ("sin_verificar", Some(ajustada))
            } else {
                ("inconsistente", None)
            }
        }
        None => match diluidas {
            Some(d) => ("promedio_diluido", Some(d)),
            None => ("sin_acciones", None),
        },
    }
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
    let mejor = p
        .iter()
        .max_by(|a, b| (a.fin, a.presentado, &a.accession).cmp(&(b.fin, b.presentado, &b.accession)))?;
    let total = suma_distinta(
        p.iter()
            .filter(|c| c.fin == mejor.fin && c.accession == mejor.accession)
            .map(|c| c.valor)
            .collect(),
    );
    let balance = balances
        .get(&(simbolo.to_string(), mejor.accession.clone()))
        .and_then(|b| {
            let fin = b.iter().map(|x| x.0).max()?;
            Some(suma_distinta(b.iter().filter(|x| x.0 == fin).map(|x| x.1).collect()))
        });
    Some((total, mejor.presentado, balance))
}

// Patrimonio de la fila de fundamentales con la fecha de cierre dada (cualquier tipo de período).
fn ultimo_patrimonio(col: &HashMap<String, usize>, filas: &[FilaF], fin: NaiveDate) -> Option<f64> {
    filas
        .iter()
        .filter(|f| f.fin == fin)
        .find_map(|f| f.v[col["StockholdersEquity"]])
}

pub struct Valoracion {
    pub cabecera: Vec<String>,
    pub campos: Vec<(String, Option<f64>, Fmt)>,
}

// Valoración con el último período disponible y el precio más reciente.
pub fn valorar(
    cfg: &Config,
    e: &Entradas,
    simbolo: &str,
    filas: &[FilaF],
    ultimo: &PeriodoFiscal,
) -> Option<Valoracion> {
    let ind = &cfg.indicadores;
    let serie = e.precios.get(simbolo)?;
    let n = serie.fechas.len();
    let (fecha_precio, precio) = (serie.fechas[n - 1], serie.close[n - 1]);

    // El precio está ajustado por splits; las acciones, a la fecha de su informe: se llevan a la base actual.
    let portada =
        acciones_recientes(e.portadas.get(simbolo), &e.balances, simbolo).map(|(cobertura, presentado, balance)| {
            (
                cobertura,
                cobertura * factor_splits(e.splits.get(simbolo), presentado),
                balance,
            )
        });
    let diluidas = e
        .diluidas
        .get(simbolo)
        .map(|d| d.valor * factor_splits(e.splits.get(simbolo), d.presentado));
    let (mut bandera, mut acciones) = decidir_acciones(portada, diluidas, ind.tolerancia_acciones);
    let g = |k: &str| ultimo.v.get(k).copied();
    // Sin portada se usa el promedio diluido, que no es un dato verificado: se exige un P/S verosímil.
    if bandera == "promedio_diluido" {
        let ps = acciones
            .zip(g("Revenue_TTM").filter(|r| *r > 0.0))
            .map(|(a, r)| a * precio / r);
        if ps.is_some_and(|ps| ps < ind.ps_min || ps > ind.ps_max) {
            (bandera, acciones) = ("inconsistente", None);
        }
    }
    let cap = acciones.map(|a| a * precio);
    let ev = cap.zip(g("NetDebt")).map(|(c, d)| c + d);

    let mut campos: Vec<(String, Option<f64>, Fmt)> = vec![
        ("Price".into(), Some(precio), Fmt::Ratio),
        ("Shares".into(), acciones, Fmt::Monto),
        ("MarketCap".into(), cap, Fmt::Monto),
        ("PE".into(), ratio(cap, g("NetIncome_TTM")), Fmt::Ratio),
        ("PS".into(), ratio(cap, g("Revenue_TTM")), Fmt::Ratio),
        (
            "PB".into(),
            ratio(cap, ultimo_patrimonio(&e.col, filas, ultimo.fin)),
            Fmt::Ratio,
        ),
        ("EV".into(), ev, Fmt::Monto),
        ("EV_EBITDA".into(), ratio(ev, g("EBITDA_TTM")), Fmt::Ratio),
        ("FCFYield".into(), ratio(g("FCF_TTM"), cap), Fmt::Ratio),
        ("DividendYield".into(), ratio(g("DividendsPaid_TTM"), cap), Fmt::Ratio),
        ("BuybackYield".into(), ratio(g("ShareRepurchases_TTM"), cap), Fmt::Ratio),
    ];
    campos.extend(estadisticas(cfg, serie));
    let cabecera = vec![
        simbolo.to_string(),
        fecha_precio.format(&cfg.general.formato_fecha).to_string(),
        ultimo.fin.format(&cfg.general.formato_fecha).to_string(),
        bandera.to_string(),
    ];
    Some(Valoracion { cabecera, campos })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(a: i32, m: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, dia).unwrap()
    }

    #[test]
    fn factor_de_splits_posteriores_a_la_fecha() {
        let splits = vec![(d(2022, 6, 6), 20.0), (d(2024, 6, 10), 10.0), (d(2026, 11, 20), 8.0)];
        assert_eq!(factor_splits(Some(&splits), d(2022, 1, 1)), 1600.0);
        assert_eq!(factor_splits(Some(&splits), d(2022, 6, 6)), 80.0);
        assert_eq!(factor_splits(Some(&splits), d(2026, 10, 30)), 8.0);
        assert_eq!(factor_splits(Some(&splits), d(2026, 11, 20)), 1.0);
        assert_eq!(factor_splits(None, d(2022, 1, 1)), 1.0);
    }

    #[test]
    fn la_portada_se_acepta_si_el_balance_o_el_promedio_diluido_la_respaldan() {
        let t = 0.10;
        // El balance coincide.
        assert_eq!(
            decidir_acciones(Some((100.0, 100.0, Some(104.0))), Some(50.0), t),
            ("ok", Some(100.0))
        );
        // El balance cuenta emitidas (el doble) pero el promedio diluido respalda la portada.
        assert_eq!(
            decidir_acciones(Some((37.0, 37.0, Some(74.5))), Some(37.6), t),
            ("ok", Some(37.0))
        );
        // Un split posterior: la portada ajustada se compara con el promedio diluido ajustado.
        assert_eq!(
            decidir_acciones(Some((142.0, 1136.0, None)), Some(1232.0), t),
            ("ok", Some(1136.0))
        );
        // Promedio diluido informado en millones (caso real: 708,3 frente a 705,8 millones en portada).
        assert_eq!(
            decidir_acciones(Some((705.8e6, 705.8e6, Some(1.66e9)),), Some(708.3), t),
            ("ok", Some(705.8e6))
        );
        // Ningún dato adicional.
        assert_eq!(
            decidir_acciones(Some((100.0, 100.0, None)), None, t),
            ("sin_verificar", Some(100.0))
        );
        // Todos discrepan.
        assert_eq!(
            decidir_acciones(Some((268.0, 268.0, Some(220.0))), Some(228.0), t),
            ("inconsistente", None)
        );
    }

    #[test]
    fn sin_portada_se_usa_el_promedio_diluido() {
        assert_eq!(
            decidir_acciones(None, Some(2573.0), 0.10),
            ("promedio_diluido", Some(2573.0))
        );
        assert_eq!(decidir_acciones(None, None, 0.10), ("sin_acciones", None));
    }

    #[test]
    fn suma_distinta_descarta_repetidos() {
        assert_eq!(suma_distinta(vec![5.0, 3.0, 5.0]), 8.0);
        assert_eq!(suma_distinta(vec![]), 0.0);
    }

    #[test]
    fn acciones_de_la_portada_mas_reciente() {
        let p = |fin, pres, acc: &str, v| Portada {
            fin,
            presentado: pres,
            accession: acc.to_string(),
            valor: v,
        };
        let portadas = vec![
            p(d(2026, 1, 15), d(2026, 1, 30), "A1", 100.0),
            p(d(2026, 4, 15), d(2026, 4, 30), "A2", 90.0),
            p(d(2026, 4, 15), d(2026, 4, 30), "A2", 10.0),
        ];
        let mut balances = HashMap::new();
        balances.insert(("X".to_string(), "A2".to_string()), vec![(d(2026, 3, 31), 99.0)]);
        let (total, presentado, balance) = acciones_recientes(Some(&portadas), &balances, "X").unwrap();
        assert_eq!((total, presentado, balance), (100.0, d(2026, 4, 30), Some(99.0)));
        assert!(acciones_recientes(None, &balances, "X").is_none());
    }
}
