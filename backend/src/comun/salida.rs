// Escritura atómica: se escribe a un archivo parcial y se renombra al terminar.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::Resultado;

const BUFFER: usize = 1 << 20;
const EXTENSION_PARCIAL: &str = "part";

// Si no se llama a `cerrar` (error o interrupción) el destino anterior queda intacto.
pub struct Atomico {
    destino: PathBuf,
    parcial: PathBuf,
    escritor: Option<BufWriter<File>>,
}

impl Atomico {
    pub fn crear(destino: impl AsRef<Path>) -> Resultado<Atomico> {
        let destino = destino.as_ref().to_path_buf();
        if let Some(carpeta) = destino.parent().filter(|c| !c.as_os_str().is_empty()) {
            fs::create_dir_all(carpeta).map_err(|e| format!("no se pudo crear {}: {e}", carpeta.display()))?;
        }
        let mut parcial = destino.clone().into_os_string();
        parcial.push(".");
        parcial.push(EXTENSION_PARCIAL);
        let parcial = PathBuf::from(parcial);
        let archivo = File::create(&parcial).map_err(|e| format!("no se pudo crear {}: {e}", parcial.display()))?;
        Ok(Atomico {
            destino,
            parcial,
            escritor: Some(BufWriter::with_capacity(BUFFER, archivo)),
        })
    }

    pub fn cerrar(mut self) -> Resultado<()> {
        let mut escritor = self.escritor.take().ok_or("archivo ya cerrado")?;
        escritor.flush()?;
        drop(escritor);
        fs::rename(&self.parcial, &self.destino)
            .map_err(|e| format!("no se pudo escribir {}: {e}", self.destino.display()))?;
        Ok(())
    }
}

impl Write for Atomico {
    fn write(&mut self, datos: &[u8]) -> io::Result<usize> {
        self.escritor.as_mut().expect("archivo cerrado").write(datos)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.escritor.as_mut().expect("archivo cerrado").flush()
    }
}

impl Drop for Atomico {
    fn drop(&mut self) {
        if self.escritor.take().is_some() {
            let _ = fs::remove_file(&self.parcial);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruta(nombre: &str) -> PathBuf {
        std::env::temp_dir().join(format!("sp500_{}_{nombre}", std::process::id()))
    }

    #[test]
    fn el_destino_aparece_solo_al_cerrar() {
        let destino = ruta("cerrar.csv");
        let mut a = Atomico::crear(&destino).unwrap();
        a.write_all(b"a,b\n").unwrap();
        assert!(!destino.exists());
        a.cerrar().unwrap();
        assert_eq!(fs::read_to_string(&destino).unwrap(), "a,b\n");
        fs::remove_file(&destino).unwrap();
    }

    #[test]
    fn crea_la_carpeta_del_destino() {
        let carpeta = ruta("carpeta_nueva");
        let destino = carpeta.join("datos.csv");
        let mut a = Atomico::crear(&destino).unwrap();
        a.write_all(b"x").unwrap();
        a.cerrar().unwrap();
        assert_eq!(fs::read_to_string(&destino).unwrap(), "x");
        fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn sin_cerrar_se_conserva_el_destino_anterior() {
        let destino = ruta("previo.csv");
        fs::write(&destino, "anterior").unwrap();
        {
            let mut a = Atomico::crear(&destino).unwrap();
            a.write_all(b"nuevo").unwrap();
        }
        assert_eq!(fs::read_to_string(&destino).unwrap(), "anterior");
        assert!(!ruta("previo.csv.part").exists());
        fs::remove_file(&destino).unwrap();
    }
}
