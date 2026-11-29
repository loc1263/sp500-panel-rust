# Panel de datos del S&P 500

**Sitio:** https://loc1263.github.io/sp500-panel-rust/

Descarga cada día los precios y los estados financieros de las empresas del S&P 500, calcula indicadores de calidad,
valor, riesgo y retorno, y publica un sitio estático con screening, análisis de riesgo, carteras de gestores y una
ficha por empresa.

> Herramienta de apoyo al análisis. **No es una recomendación de inversión.**

## Arquitectura

```
Yahoo Finance ─┐
               ├─► backend (Rust) ─► CSV ─► backend/analisis (Python) ─► JSON ─► frontend (Astro) ─► sitio estático
SEC EDGAR ─────┘
```

| Componente | Función |
|---|---|
| `backend` (Rust) | Pipeline en cuatro etapas: `precios` (Yahoo Finance), `sec` (10-K y 10-Q), `indicadores` y `carteras` (13F) |
| `backend/analisis` (Python) | Screening por sector, riesgo y retorno; exporta el contrato de datos en JSON |
| `frontend` (Astro) | Sitio estático: resumen, screening, riesgo, empresas, carteras y fichas |
| `.github` | Corrida diaria, verificación en cada push y Dependabot |

## Requisitos

- Rust (estable), Python 3.12 o superior y Node 22 o superior.
- Un contacto para la SEC, que lo exige en cada solicitud: «Nombre correo@dominio.com».

## Uso

```bash
# Contacto para la SEC (no se versiona)
printf '[sec]\nuser_agent = "Nombre Apellido correo@dominio.com"\n' > backend/config.local.toml

# Backend: descarga, calcula y exporta los datos
cd backend
cargo run --release
pip install -r analisis/requirements.txt
python -m analisis

# Frontend: compila el sitio en frontend/dist
cd ../frontend
npm ci
npm run build
```

Opciones del pipeline: `cargo run --release -- precios sec` (solo esas etapas), `-- --simbolos AAPL,MSFT` (modo
parcial para pruebas) y `-- --help`. Los parámetros están en `backend/config.toml` y `backend/analisis/config.toml`.

## Publicación

`.github/workflows/actualizacion-diaria.yml` corre de lunes a viernes a las 23:00 UTC (y manualmente desde *Actions*)
y publica el sitio en GitHub Pages. Requiere:

1. El secreto `SEC_USER_AGENT` en *Settings → Secrets and variables → Actions*.
2. *Settings → Pages → Source: GitHub Actions*.

## Calidad

```bash
cd backend
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --release
ruff check . && ruff format --check . && python -m unittest discover -s analisis/tests -t .

cd ../frontend
npx astro check
```

El contrato de datos entre backend y frontend está versionado; se verifica con una prueba del backend y con la
validación del frontend al compilar.

## Límites de los datos

- **Fuentes:** SEC EDGAR y Yahoo Finance; conviene revisar las condiciones de uso de Yahoo antes de publicar.
- **Sesgo de supervivencia:** el universo son las empresas que hoy integran el índice.
- **Fundamentales reexpresados:** se usa la última versión de cada cifra; no sirven para simular lo que se sabía en
  cada fecha.
- **Carteras 13F:** foto trimestral con hasta 45 días de retraso; solo acciones de EE. UU., sin posiciones cortas ni
  efectivo.
- **Capitalización:** algunas empresas con varias clases de acciones quedan sin valoración.

Los criterios de cálculo se detallan en `CLAUDE.md`.
