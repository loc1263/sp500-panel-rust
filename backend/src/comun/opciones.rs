// Opciones de línea de comandos comunes a todas las etapas; sobrescriben lo definido en config.toml.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use crate::Resultado;

const SUFIJO_PARCIAL: &str = "_parcial";

#[derive(Default, Clone)]
pub struct Opciones {
    pub simbolos: Option<Vec<String>>,
    pub limite: Option<usize>,
    pub anios: Option<u32>,
}

impl Opciones {
    // Con un subconjunto de símbolos los archivos van aparte para no pisar los completos.
    pub fn parcial(&self) -> bool {
        self.simbolos.is_some() || self.limite.is_some()
    }

    // Ruta de un archivo de salida o de entrada: en modo parcial lleva el sufijo `_parcial` antes de la extensión.
    pub fn ruta(&self, base: &str) -> String {
        if !self.parcial() {
            return base.to_string();
        }
        let inicio_nombre = base.rfind(['/', '\\']).map_or(0, |i| i + 1);
        match base[inicio_nombre..].rfind('.') {
            Some(i) => format!(
                "{}{SUFIJO_PARCIAL}{}",
                &base[..inicio_nombre + i],
                &base[inicio_nombre + i..]
            ),
            None => format!("{base}{SUFIJO_PARCIAL}"),
        }
    }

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
                "--simbolos" => o.simbolos = Some(valor.split(',').map(|s| s.trim().to_uppercase()).collect()),
                _ => return Err(format!("argumento desconocido: {clave}").into()),
            }
        }
        Ok((posicionales, o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn separa_etapas_y_opciones() {
        let (etapas, o) =
            Opciones::desde_args(&args(&["precios", "--simbolos", "aapl, msft", "--limite", "5", "sec"])).unwrap();
        assert_eq!(etapas, ["precios", "sec"]);
        assert_eq!(o.simbolos, Some(vec!["AAPL".to_string(), "MSFT".to_string()]));
        assert_eq!(o.limite, Some(5));
        assert_eq!(o.anios, None);
    }

    #[test]
    fn el_modo_parcial_agrega_sufijo_a_las_rutas() {
        let completo = Opciones::default();
        assert!(!completo.parcial());
        assert_eq!(completo.ruta("datos/precios.csv"), "datos/precios.csv");

        let parcial = Opciones {
            limite: Some(3),
            ..Opciones::default()
        };
        assert!(parcial.parcial());
        assert_eq!(parcial.ruta("precios.csv"), "precios_parcial.csv");
        assert_eq!(parcial.ruta("datos.v2/precios.csv"), "datos.v2/precios_parcial.csv");
        assert_eq!(parcial.ruta("datos.v2/precios"), "datos.v2/precios_parcial");

        let con_simbolos = Opciones {
            simbolos: Some(vec!["AAPL".into()]),
            ..Opciones::default()
        };
        assert!(con_simbolos.parcial());
    }

    #[test]
    fn rechaza_opciones_invalidas() {
        assert!(Opciones::desde_args(&args(&["--desconocida", "1"])).is_err());
        assert!(Opciones::desde_args(&args(&["--limite"])).is_err());
        assert!(Opciones::desde_args(&args(&["--anios", "x"])).is_err());
    }
}
