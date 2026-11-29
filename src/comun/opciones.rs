// Opciones de línea de comandos comunes a todas las etapas; sobrescriben lo definido en config.toml.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use crate::Resultado;

#[derive(Default, Clone)]
pub struct Opciones {
    pub simbolos: Option<Vec<String>>,
    pub limite: Option<usize>,
    pub anios: Option<u32>,
}

impl Opciones {
    // Devuelve los argumentos posicionales (subcomandos) y las opciones reconocidas.
    pub fn desde_args(args: &[String]) -> Resultado<(Vec<String>, Opciones)> {
        let mut o = Opciones::default();
        let mut posicionales = Vec::new();
        let mut args = args.iter();
        while let Some(clave) = args.next() {
            if !clave.starts_with("--") {
                posicionales.push(clave.clone());
                continue;
            }
            let valor = args.next().ok_or_else(|| format!("falta el valor de {clave}"))?;
            match clave.as_str() {
                "--anios" => o.anios = Some(valor.parse()?),
                "--limite" => o.limite = Some(valor.parse()?),
                "--simbolos" => {
                    o.simbolos = Some(valor.split(',').map(|s| s.trim().to_uppercase()).collect())
                }
                _ => return Err(format!("argumento desconocido: {clave}").into()),
            }
        }
        Ok((posicionales, o))
    }
}
