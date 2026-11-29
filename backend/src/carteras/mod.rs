// Etapa carteras: descarga los 13F-HR de gestores conocidos (SEC EDGAR) y guarda sus posiciones por trimestre.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

mod xml;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Instant;

use serde::Deserialize;

use crate::Resultado;
use crate::comun::consola::{Consola, miles};
use crate::comun::http::Http;
use crate::comun::informe::Informe;
use crate::comun::opciones::Opciones;
use crate::comun::registro;
use crate::comun::salida::Atomico;
use crate::config::{Config, Gestor};

#[derive(Deserialize)]
struct Envio {
    filings: Filings,
}

#[derive(Deserialize)]
struct Filings {
    recent: Lote,
}

// Columnas paralelas, tal como las entrega la SEC.
#[derive(Deserialize)]
struct Lote {
    #[serde(rename = "accessionNumber")]
    accession: Vec<String>,
    #[serde(rename = "filingDate")]
    presentado: Vec<String>,
    #[serde(rename = "reportDate")]
    periodo: Vec<String>,
    form: Vec<String>,
}

#[derive(Deserialize)]
struct Indice {
    directory: Directorio,
}

#[derive(Deserialize)]
struct Directorio {
    item: Vec<Archivo>,
}

#[derive(Deserialize)]
struct Archivo {
    name: String,
}

struct Presentacion {
    periodo: String,
    presentado: String,
    accession: String,
}

// Posición agregada de un gestor en un trimestre.
struct Fila {
    gestor: String,
    cik: u64,
    periodo: String,
    presentado: String,
    accession: String,
    emisor: String,
    clase: String,
    cusip: String,
    valor: u64,
    acciones: u64,
    tipo: String,
    put_call: String,
}

type Descarga = (Vec<Fila>, Vec<String>);

// Hasta el 3 de enero de 2023 el valor se informaba en miles de dólares; desde entonces, en dólares. Aun así hay
// gestores que siguen usando miles: se detecta por el precio mediano implícito (valor / acciones), que en dólares
// ronda las decenas o cientos y en miles queda por debajo de 1. Devuelve el multiplicador y si hubo corrección.
fn unidades_valor(periodo: &str, posiciones: &[xml::Posicion], precio_minimo: f64) -> (u64, bool) {
    let base: u64 = if periodo < "2023-01-01" { 1000 } else { 1 };
    let mut precios: Vec<f64> = posiciones
        .iter()
        .filter(|p| p.tipo == "SH" && p.acciones > 0 && p.put_call.is_empty())
        .map(|p| (p.valor * base) as f64 / p.acciones as f64)
        .collect();
    precios.sort_by(|a, b| a.total_cmp(b));
    match precios.get(precios.len() / 2) {
        Some(mediana) if *mediana < precio_minimo => (base * 1000, true),
        _ => (base, false),
    }
}

// Los últimos `n` trimestres con un 13F-HR original; si hay varios del mismo trimestre, el más reciente.
fn ultimas_presentaciones(lote: &Lote, n: usize) -> Vec<Presentacion> {
    let mut por_periodo: HashMap<&str, Presentacion> = HashMap::new();
    for i in 0..lote.form.len() {
        if lote.form[i] != "13F-HR" {
            continue;
        }
        let nueva = Presentacion {
            periodo: lote.periodo[i].clone(),
            presentado: lote.presentado[i].clone(),
            accession: lote.accession[i].clone(),
        };
        let reemplaza = por_periodo
            .get(lote.periodo[i].as_str())
            .is_none_or(|a| a.presentado < nueva.presentado);
        if reemplaza {
            por_periodo.insert(lote.periodo[i].as_str(), nueva);
        }
    }
    let mut v: Vec<Presentacion> = por_periodo.into_values().collect();
    v.sort_by(|a, b| b.periodo.cmp(&a.periodo));
    v.truncate(n);
    v
}

// Un gestor reparte sus posiciones entre sub-gestores y cuentas: se suman por título (CUSIP y opción).
fn agregar(posiciones: Vec<xml::Posicion>) -> Vec<xml::Posicion> {
    let mut mapa: HashMap<(String, String), xml::Posicion> = HashMap::new();
    let mut orden: Vec<(String, String)> = Vec::new();
    for p in posiciones {
        let clave = (p.cusip.clone(), p.put_call.clone());
        match mapa.get_mut(&clave) {
            Some(a) => {
                a.valor += p.valor;
                a.acciones += p.acciones;
            }
            None => {
                orden.push(clave.clone());
                mapa.insert(clave, p);
            }
        }
    }
    orden.into_iter().filter_map(|c| mapa.remove(&c)).collect()
}

fn leer_presentacion(http: &Http, cfg: &Config, gestor: &Gestor, acceso: &str) -> Resultado<Vec<xml::Posicion>> {
    let c = &cfg.carteras;
    let cik = gestor.cik.to_string();
    let indice: Indice = http.json(&c.url_indice.replace("{cik}", &cik).replace("{accession}", acceso))?;
    // La tabla de posiciones es el XML que no es el documento principal.
    for archivo in indice
        .directory
        .item
        .iter()
        .filter(|a| a.name.ends_with(".xml") && a.name != "primary_doc.xml")
    {
        let url = c
            .url_archivo
            .replace("{cik}", &cik)
            .replace("{accession}", acceso)
            .replace("{archivo}", &archivo.name);
        let texto = http.reintentar(&url, |cl| Ok(cl.get(&url).send()?.error_for_status()?.text()?))?;
        let posiciones = xml::leer_tabla(&texto);
        if !posiciones.is_empty() {
            return Ok(posiciones);
        }
    }
    Err("no se encontró la tabla de posiciones".into())
}

fn descargar_gestor(http: &Http, cfg: &Config, gestor: &Gestor) -> Resultado<Descarga> {
    let c = &cfg.carteras;
    let envio: Envio = http.json(&c.url_envio.replace("{cik}", &format!("{:010}", gestor.cik)))?;
    let presentaciones = ultimas_presentaciones(&envio.filings.recent, c.trimestres);
    if presentaciones.is_empty() {
        return Err("sin 13F-HR en las presentaciones recientes".into());
    }

    let mut filas = Vec::new();
    let mut avisos = Vec::new();
    let mut en_miles_trimestres = 0;
    for pr in &presentaciones {
        match leer_presentacion(http, cfg, gestor, &pr.accession.replace('-', "")) {
            Ok(posiciones) => {
                let (k, en_miles) = unidades_valor(&pr.periodo, &posiciones, c.precio_minimo_mediano);
                if en_miles && pr.periodo.as_str() >= "2023-01-01" {
                    en_miles_trimestres += 1;
                }
                for p in agregar(posiciones) {
                    filas.push(Fila {
                        gestor: gestor.nombre.clone(),
                        cik: gestor.cik,
                        periodo: pr.periodo.clone(),
                        presentado: pr.presentado.clone(),
                        accession: pr.accession.clone(),
                        emisor: p.emisor,
                        clase: p.clase,
                        cusip: p.cusip,
                        valor: p.valor * k,
                        acciones: p.acciones,
                        tipo: p.tipo,
                        put_call: p.put_call,
                    });
                }
            }
            Err(e) => {
                let mensaje = format!("{} {}: {e}", gestor.nombre, pr.periodo);
                registro::aviso("carteras", &mensaje);
                avisos.push(mensaje);
            }
        }
    }
    if en_miles_trimestres > 0 {
        let mensaje = format!(
            "{}: valores informados en miles de dólares en {en_miles_trimestres} trimestres (corregidos)",
            gestor.nombre
        );
        registro::aviso("carteras", &mensaje);
        avisos.push(mensaje);
    }
    if filas.is_empty() {
        return Err("ningún 13F-HR se pudo leer".into());
    }
    Ok((filas, avisos))
}

pub fn ejecutar(cfg: &Arc<Config>, opciones: &Opciones, consola: &Consola) -> Resultado<Informe> {
    let inicio = Instant::now();
    let progreso = consola.etapa("carteras");
    let c = &cfg.carteras;
    let s = &cfg.sec;
    let http = Arc::new(Http::nuevo(
        "carteras",
        &s.user_agent,
        s.timeout_s,
        s.intervalo_ms,
        s.reintentos,
        s.espera_reintento_ms,
    )?);

    let mut gestores = c.gestores.clone();
    if let Some(n) = opciones.limite {
        gestores.truncate(n);
    }
    let gestores = Arc::new(gestores);
    let total = gestores.len();
    registro::info(
        "carteras",
        format!(
            "iniciando: {total} gestores, {} trimestres cada uno, {} hilos",
            c.trimestres, c.hilos
        ),
    );
    progreso.iniciar(total);

    let siguiente = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel();
    let hilos: Vec<_> = (0..c.hilos)
        .map(|_| {
            let (http, cfg, gestores, siguiente, tx) = (
                http.clone(),
                cfg.clone(),
                gestores.clone(),
                siguiente.clone(),
                tx.clone(),
            );
            thread::spawn(move || {
                loop {
                    let i = siguiente.fetch_add(1, Ordering::SeqCst);
                    let Some(g) = gestores.get(i) else { break };
                    if tx.send((i, descargar_gestor(&http, &cfg, g))).is_err() {
                        break;
                    }
                }
            })
        })
        .collect();
    drop(tx);

    let mut resultados: Vec<Option<Resultado<Descarga>>> = (0..total).map(|_| None).collect();
    for (i, r) in rx.iter() {
        progreso.avanzar();
        match &r {
            Ok((filas, _)) => registro::info(
                "carteras",
                format!("{}: {} posiciones", gestores[i].nombre, filas.len()),
            ),
            Err(e) => {
                let mensaje = format!("{}: {e}", gestores[i].nombre);
                registro::error("carteras", &mensaje);
                progreso.error(&mensaje);
            }
        }
        resultados[i] = Some(r);
    }
    for h in hilos {
        let _ = h.join();
    }

    let salida = opciones.ruta(&c.salida);
    let mut escritor = csv::Writer::from_writer(Atomico::crear(&salida)?);
    escritor.write_record([
        "Manager",
        "CIK",
        "Period",
        "Filed",
        "Accession",
        "Issuer",
        "Class",
        "CUSIP",
        "Value",
        "Shares",
        "ShareType",
        "PutCall",
    ])?;
    let mut fallidos = Vec::new();
    let mut avisos = Vec::new();
    let mut ultimos: Vec<(String, String)> = Vec::new();
    let mut n_filas = 0;
    for (g, r) in gestores.iter().zip(resultados) {
        match r {
            Some(Ok((mut filas, av))) => {
                avisos.extend(av);
                filas.sort_by(|a, b| a.periodo.cmp(&b.periodo).then(b.valor.cmp(&a.valor)));
                if let Some(u) = filas.last() {
                    ultimos.push((g.nombre.clone(), u.periodo.clone()));
                }
                for f in &filas {
                    escritor.write_record([
                        &f.gestor,
                        &f.cik.to_string(),
                        &f.periodo,
                        &f.presentado,
                        &f.accession,
                        &f.emisor,
                        &f.clase,
                        &f.cusip,
                        &f.valor.to_string(),
                        &f.acciones.to_string(),
                        &f.tipo,
                        &f.put_call,
                    ])?;
                }
                n_filas += filas.len();
            }
            Some(Err(e)) => fallidos.push(format!("{}: {e}", g.nombre)),
            None => fallidos.push(format!("{}: sin resultado", g.nombre)),
        }
    }
    escritor.flush()?;
    escritor
        .into_inner()
        .map_err(|e| format!("no se pudo escribir {salida}: {e}"))?
        .cerrar()?;

    // Un gestor cuyo último 13F es anterior al del resto (dejó de presentar o se atrasó) se avisa.
    let reciente = ultimos.iter().map(|(_, p)| p.as_str()).max().unwrap_or("").to_string();
    for (nombre, periodo) in ultimos.iter().filter(|(_, p)| *p < reciente) {
        let mensaje = format!("{nombre}: último 13F del {periodo}, el resto llega al {reciente}");
        registro::aviso("carteras", &mensaje);
        avisos.push(mensaje);
    }

    progreso.terminar(fallidos.is_empty());
    registro::info(
        "carteras",
        format!(
            "terminado: {n_filas} posiciones en {salida}, {} fallidos",
            fallidos.len()
        ),
    );
    Ok(Informe {
        etapa: "carteras",
        procesados: total - fallidos.len(),
        fallidos,
        detalle: vec![format!(
            "{} posiciones de {} gestores → {salida}",
            miles(n_filas),
            ultimos.len()
        )],
        avisos,
        duracion: inicio.elapsed(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lote(datos: &[(&str, &str, &str, &str)]) -> Lote {
        Lote {
            form: datos.iter().map(|d| d.0.to_string()).collect(),
            periodo: datos.iter().map(|d| d.1.to_string()).collect(),
            presentado: datos.iter().map(|d| d.2.to_string()).collect(),
            accession: datos.iter().map(|d| d.3.to_string()).collect(),
        }
    }

    #[test]
    fn toma_los_ultimos_trimestres_con_13f_hr_original() {
        let l = lote(&[
            ("13F-HR", "2026-09-30", "2026-11-14", "A3"),
            ("8-K", "", "2026-10-01", "X"),
            ("13F-HR/A", "2026-06-30", "2026-09-01", "A2b"),
            ("13F-HR", "2026-06-30", "2026-08-14", "A2"),
            ("13F-HR", "2026-03-31", "2026-05-15", "A1"),
        ]);
        let u = ultimas_presentaciones(&l, 2);
        assert_eq!(u.len(), 2);
        assert_eq!((u[0].periodo.as_str(), u[0].accession.as_str()), ("2026-09-30", "A3"));
        assert_eq!((u[1].periodo.as_str(), u[1].accession.as_str()), ("2026-06-30", "A2"));
    }

    #[test]
    fn con_varios_originales_del_mismo_trimestre_gana_el_mas_reciente() {
        let l = lote(&[
            ("13F-HR", "2026-03-31", "2026-05-01", "viejo"),
            ("13F-HR", "2026-03-31", "2026-05-20", "nuevo"),
        ]);
        assert_eq!(ultimas_presentaciones(&l, 8)[0].accession, "nuevo");
    }

    #[test]
    fn suma_las_filas_repetidas_de_un_mismo_titulo_pero_no_mezcla_opciones() {
        let p = |cusip: &str, valor: u64, acciones: u64, pc: &str| xml::Posicion {
            cusip: cusip.into(),
            valor,
            acciones,
            put_call: pc.into(),
            ..Default::default()
        };
        let a = agregar(vec![
            p("AAA", 10, 1, ""),
            p("BBB", 5, 5, ""),
            p("AAA", 30, 3, ""),
            p("AAA", 7, 7, "Put"),
        ]);
        assert_eq!(a.len(), 3);
        assert_eq!((a[0].cusip.as_str(), a[0].valor, a[0].acciones), ("AAA", 40, 4));
        assert_eq!((a[2].cusip.as_str(), a[2].put_call.as_str()), ("AAA", "Put"));
    }

    fn posicion(valor: u64, acciones: u64) -> xml::Posicion {
        xml::Posicion {
            valor,
            acciones,
            tipo: "SH".into(),
            ..Default::default()
        }
    }

    #[test]
    fn los_valores_anteriores_a_2023_estaban_en_miles() {
        let en_miles = [posicion(250, 1000), posiciones_precio(100)];
        assert_eq!(unidades_valor("2022-12-31", &en_miles, 2.0), (1000, false));
        assert_eq!(
            unidades_valor("2023-03-31", &[posicion(250_000, 1000)], 2.0),
            (1, false)
        );
    }

    fn posiciones_precio(precio: u64) -> xml::Posicion {
        posicion(precio * 1000, 1000)
    }

    #[test]
    fn detecta_el_valor_en_miles_por_el_precio_implicito() {
        // Precios implícitos de 0,25 a 0,9 dólares: el valor viene en miles.
        let miles = [posicion(250, 1000), posicion(400, 1000), posicion(900, 1000)];
        assert_eq!(unidades_valor("2026-09-30", &miles, 2.0), (1000, true));
        // Precios implícitos de decenas y cientos de dólares: ya está en dólares.
        let dolares = [posicion(250_000, 1000), posicion(40_000, 1000), posicion(90_000, 1000)];
        assert_eq!(unidades_valor("2026-09-30", &dolares, 2.0), (1, false));
        // Las opciones y los bonos no cuentan para el precio.
        let mut opcion = posicion(1, 1000);
        opcion.put_call = "Put".into();
        assert_eq!(
            unidades_valor("2026-09-30", &[opcion, posicion(250_000, 1000)], 2.0),
            (1, false)
        );
        assert_eq!(unidades_valor("2026-09-30", &[], 2.0), (1, false));
    }
}
