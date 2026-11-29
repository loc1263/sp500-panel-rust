// Cliente HTTP compartido: ritmo máximo común a todos los hilos y reintentos con espera creciente.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use serde::de::DeserializeOwned;

use super::registro;
use crate::Resultado;

pub struct Http {
    nombre: String,
    cliente: Client,
    siguiente: Mutex<Instant>,
    intervalo: Duration,
    reintentos: u32,
    espera_reintento: Duration,
}

impl Http {
    // Con `intervalo_ms` = 0 no se limita el ritmo.
    // `nombre` identifica la etapa en el registro.
    pub fn nuevo(
        nombre: &str,
        user_agent: &str,
        timeout_s: u64,
        intervalo_ms: u64,
        reintentos: u32,
        espera_reintento_ms: u64,
    ) -> Resultado<Http> {
        Ok(Http {
            nombre: nombre.to_string(),
            cliente: Client::builder()
                .user_agent(user_agent)
                .timeout(Duration::from_secs(timeout_s))
                .build()?,
            siguiente: Mutex::new(Instant::now()),
            intervalo: Duration::from_millis(intervalo_ms),
            reintentos,
            espera_reintento: Duration::from_millis(espera_reintento_ms),
        })
    }

    fn esperar_turno(&self) {
        if self.intervalo.is_zero() {
            return;
        }
        let espera = {
            let mut s = self.siguiente.lock().unwrap();
            let turno = (*s).max(Instant::now());
            *s = turno + self.intervalo;
            turno - Instant::now().min(turno)
        };
        if !espera.is_zero() {
            thread::sleep(espera);
        }
    }

    // `contexto` (símbolo o URL) acompaña cada intento fallido en el registro.
    // Ejecuta `f` hasta `reintentos` veces; cada intento respeta el ritmo y, si falla, espera más que el anterior.
    pub fn reintentar<T>(&self, contexto: &str, mut f: impl FnMut(&Client) -> Resultado<T>) -> Resultado<T> {
        let mut ultimo = None;
        for intento in 1..=self.reintentos {
            self.esperar_turno();
            match f(&self.cliente) {
                Ok(v) => return Ok(v),
                Err(e) => {
                    registro::aviso(
                        &self.nombre,
                        format!("{contexto}: intento {intento}/{} falló: {e}", self.reintentos),
                    );
                    ultimo = Some(e);
                    thread::sleep(self.espera_reintento * intento);
                }
            }
        }
        Err(ultimo.unwrap_or_else(|| "sin intentos configurados".into()))
    }

    pub fn json<T: DeserializeOwned>(&self, url: &str) -> Resultado<T> {
        self.reintentar(url, |c| Ok(c.get(url).send()?.error_for_status()?.json()?))
    }
}
