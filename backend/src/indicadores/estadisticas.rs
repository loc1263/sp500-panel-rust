// Retornos, volatilidad, caída máxima y rango de 52 semanas a partir de la serie de precios.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use chrono::Months;

use super::Fmt;
use super::lectura::Precios;
use crate::config::Config;

pub fn estadisticas(cfg: &Config, s: &Precios) -> Vec<(String, Option<f64>, Fmt)> {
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
        campos.push((
            format!("Return_{h}M"),
            i.map(|i| s.adj[n - 1] / s.adj[i] - 1.0),
            Fmt::Ratio,
        ));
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
