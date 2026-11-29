// Valoración actual: acciones, capitalización, múltiplos y estadísticas de precio.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::collections::HashMap;

use chrono::NaiveDate;

use super::estadisticas::estadisticas;
use super::lectura::{Entradas, FilaF, Portada};
use super::periodos::PeriodoFiscal;
use super::{ratio, Fmt};
use crate::config::Config;

// Factor acumulado de todos los splits posteriores a `desde`. No hay límite superior: Yahoo ajusta los precios
// por todos sus splits, incluso uno posterior a la última barra con precio (ocurre cuando faltan los precios
// tras el split).
fn factor_splits(splits: Option<&Vec<(NaiveDate, f64)>>, desde: NaiveDate) -> f64 {
    splits.map_or(1.0, |s| s.iter().filter(|(d, _)| *d > desde).map(|(_, r)| r).product())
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

// Patrimonio de la fila de fundamentales con la fecha de cierre dada (cualquier tipo de período).
fn ultimo_patrimonio(col: &HashMap<String, usize>, filas: &[FilaF], fin: NaiveDate) -> Option<f64> {
    filas.iter().filter(|f| f.fin == fin).find_map(|f| f.v[col["StockholdersEquity"]])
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
    let mut bandera = "sin_acciones";
    let mut acciones = None;
    if let Some((cobertura, presentado, balance)) =
        acciones_recientes(e.portadas.get(simbolo), &e.balances, simbolo)
    {
        let ajustadas = cobertura * factor_splits(e.splits.get(simbolo), presentado);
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
        ("PB".into(), ratio(cap, ultimo_patrimonio(&e.col, filas, ultimo.fin)), Fmt::Ratio),
        ("EV_Simplified".into(), ev, Fmt::Monto),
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
    fn suma_distinta_descarta_repetidos() {
        assert_eq!(suma_distinta(vec![5.0, 3.0, 5.0]), 8.0);
        assert_eq!(suma_distinta(vec![]), 0.0);
    }

    #[test]
    fn acciones_de_la_portada_mas_reciente() {
        let p = |fin, pres, acc: &str, v| Portada { fin, presentado: pres, accession: acc.to_string(), valor: v };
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
