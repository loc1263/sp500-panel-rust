// Salida de consola: banner, barras de progreso por etapa y reporte final.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use console::style;
use indicatif::{MultiProgress, ProgressBar, ProgressDrawTarget, ProgressStyle};

use super::informe::Informe;
use super::tiempo;

const ANCHO: usize = 66;
const MAX_FALLIDOS_VISIBLES: usize = 8;
const MAX_CARACTERES_LINEA: usize = 100;

// Sin terminal (redirección a archivo, pipe) no se dibujan barras: solo líneas simples.
pub struct Consola {
    mp: MultiProgress,
    interactiva: bool,
}

pub struct Progreso {
    barra: ProgressBar,
    nombre: String,
    interactiva: bool,
    terminada: AtomicBool,
}

fn plantilla(texto: &str) -> ProgressStyle {
    ProgressStyle::with_template(texto)
        .expect("plantilla de progreso válida")
        .progress_chars("█░")
}

impl Consola {
    pub fn nueva() -> Consola {
        let interactiva = std::io::stderr().is_terminal();
        let destino = if interactiva {
            ProgressDrawTarget::stderr_with_hz(10)
        } else {
            ProgressDrawTarget::hidden()
        };
        Consola {
            mp: MultiProgress::with_draw_target(destino),
            interactiva,
        }
    }

    pub fn etapa(&self, nombre: &str) -> Progreso {
        let barra = self.mp.add(ProgressBar::new_spinner());
        barra.set_style(plantilla("{spinner:.cyan} {prefix:.bold} {msg}  {elapsed}"));
        barra.set_prefix(format!("{nombre:<12}"));
        barra.set_message("preparando…");
        barra.enable_steady_tick(Duration::from_millis(100));
        if !self.interactiva {
            println!("▸ {nombre}: iniciando");
        }
        Progreso {
            barra,
            nombre: nombre.to_string(),
            interactiva: self.interactiva,
            terminada: AtomicBool::new(false),
        }
    }
}

impl Progreso {
    pub fn iniciar(&self, total: usize) {
        self.barra.set_length(total as u64);
        self.barra.set_position(0);
        self.barra.set_message("");
        self.barra.set_style(plantilla(
            "{spinner:.cyan} {prefix:.bold} {bar:28.cyan/blue} {pos:>4}/{len:<4} {percent:>3}%  {elapsed:>5}  {msg}",
        ));
    }

    pub fn avanzar(&self) {
        self.barra.inc(1);
    }

    pub fn mensaje(&self, texto: &str) {
        self.barra.set_message(texto.to_string());
    }

    // Línea de aviso o error por encima de las barras.
    pub fn aviso(&self, texto: &str) {
        if self.interactiva {
            self.barra.println(texto);
        } else {
            println!("{texto}");
        }
    }

    pub fn error(&self, texto: &str) {
        self.aviso(&format!("{} {}: {texto}", style("✖").red(), self.nombre));
    }

    pub fn terminar(&self, correcta: bool) {
        self.terminada.store(true, Ordering::SeqCst);
        let marca = if correcta {
            style("✔").green()
        } else {
            style("✖").red()
        };
        self.barra.set_style(plantilla(
            "{msg} {prefix:.bold} {bar:28.cyan/blue} {pos:>4}/{len:<4} {percent:>3}%  {elapsed:>5}",
        ));
        self.barra.finish_with_message(marca.to_string());
        if !self.interactiva {
            println!("{marca} {}: terminada", self.nombre);
        }
    }
}

impl Drop for Progreso {
    fn drop(&mut self) {
        if !self.terminada.load(Ordering::SeqCst) {
            self.barra.abandon_with_message(style("✖").red().to_string());
        }
    }
}

// Separador de miles con punto: 623485 → "623.485".
pub fn miles(n: usize) -> String {
    let digitos = n.to_string();
    let mut s = String::new();
    for (i, c) in digitos.chars().enumerate() {
        if i > 0 && (digitos.len() - i).is_multiple_of(3) {
            s.push('.');
        }
        s.push(c);
    }
    s
}

fn recortar(texto: &str) -> String {
    if texto.chars().count() <= MAX_CARACTERES_LINEA {
        texto.to_string()
    } else {
        format!("{}…", texto.chars().take(MAX_CARACTERES_LINEA).collect::<String>())
    }
}

fn caja(lineas: &[String]) -> String {
    let borde = "─".repeat(ANCHO);
    let mut s = format!("╭{borde}╮\n");
    for l in lineas {
        let relleno = ANCHO.saturating_sub(l.chars().count() + 2);
        s.push_str(&format!("│  {l}{}│\n", " ".repeat(relleno)));
    }
    s.push_str(&format!("╰{borde}╯"));
    s
}

pub fn banner(momento: &str, modo: &str, etapas: &[String], paralelo: bool) {
    let ejecucion = if paralelo { "paralela" } else { "secuencial" };
    println!();
    println!(
        "{}",
        caja(&[
            style("SP500 · Pipeline de datos").bold().to_string_sin_ansi(),
            String::new(),
            format!("Inicio    {momento}"),
            format!("Modo      {modo}"),
            format!("Etapas    {} ({ejecucion})", etapas.join(" → ")),
        ])
    );
    println!();
}

// Quita los códigos de color para poder medir el ancho de la línea dentro de la caja.
trait SinAnsi {
    fn to_string_sin_ansi(self) -> String;
}

impl SinAnsi for console::StyledObject<&str> {
    fn to_string_sin_ansi(self) -> String {
        console::strip_ansi_codes(&self.to_string()).to_string()
    }
}

pub fn reporte(informes: &[Informe], total: Duration, error: Option<&str>, log: Option<&str>) {
    let linea = "─".repeat(ANCHO + 2);
    println!("\n{}", style("RESULTADOS").bold());
    println!("{linea}");
    for i in informes {
        let marca = if i.fallidos.is_empty() {
            style("✔").green()
        } else {
            style("⚠").yellow()
        };
        println!(
            " {marca} {:<12} {:>6} procesados · {} fallidos · {}",
            i.etapa,
            miles(i.procesados),
            i.fallidos.len(),
            tiempo::formato(i.duracion)
        );
        for d in &i.detalle {
            println!("     {}", style(recortar(d)).dim());
        }
        for a in &i.avisos {
            println!("     {} {}", style("⚠").yellow(), recortar(a));
        }
        for f in i.fallidos.iter().take(MAX_FALLIDOS_VISIBLES) {
            println!("     {} {}", style("✖").red(), recortar(f));
        }
        if i.fallidos.len() > MAX_FALLIDOS_VISIBLES {
            println!("     … y {} más (ver el log)", i.fallidos.len() - MAX_FALLIDOS_VISIBLES);
        }
    }
    println!("{linea}");
    println!(" Tiempo total  {}", style(tiempo::formato(total)).bold());
    if let Some(l) = log {
        println!(" Log           {l}");
    }
    if let Some(e) = error {
        println!("\n {} {}", style("✖ Pipeline detenido:").red().bold(), e);
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_plantillas_de_progreso_son_validas() {
        let consola = Consola::nueva();
        let p = consola.etapa("prueba");
        p.mensaje("leyendo");
        p.iniciar(3);
        p.avanzar();
        p.terminar(true);
    }

    #[test]
    fn separador_de_miles() {
        assert_eq!(miles(0), "0");
        assert_eq!(miles(999), "999");
        assert_eq!(miles(1000), "1.000");
        assert_eq!(miles(623485), "623.485");
        assert_eq!(miles(4120793), "4.120.793");
    }

    #[test]
    fn recorta_lineas_largas() {
        let larga = "x".repeat(300);
        assert_eq!(recortar(&larga).chars().count(), MAX_CARACTERES_LINEA + 1);
        assert_eq!(recortar("corta"), "corta");
    }

    #[test]
    fn la_caja_mantiene_el_ancho() {
        let c = caja(&["uno".to_string(), String::new()]);
        for l in c.lines() {
            assert_eq!(l.chars().count(), ANCHO + 2, "{l}");
        }
    }
}
