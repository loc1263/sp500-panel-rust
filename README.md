# Panel de datos del S&P 500

Descarga cada día los precios y los estados financieros de las empresas del S&P 500, calcula indicadores
(calidad, valor, riesgo y retorno) y publica un sitio web estático con un screening, un análisis de riesgo y
una ficha por empresa.

> Herramienta de apoyo al análisis. **No es una recomendación de inversión.**

## Cómo está organizado

```
backend/    pipeline en Rust (descarga y calcula) + análisis en Python (exporta JSON)
frontend/   sitio estático en Astro
.github/    corrida diaria, verificación en cada push y Dependabot
```

```
Yahoo Finance ─┐
               ├─► backend (Rust)  ─► CSV ─► backend/analisis (Python) ─► JSON ─► frontend (Astro) ─► sitio estático
SEC EDGAR ─────┘
```

| Parte | Qué hace |
|---|---|
| `backend` · etapa `precios` | Precios diarios de 5 años, splits, sector de cada empresa, el índice S&P 500 y la tasa de las letras del Tesoro (Yahoo Finance) |
| `backend` · etapa `sec` | Estados financieros de los 10-K y 10-Q (XBRL `companyfacts` de la SEC) |
| `backend` · etapa `indicadores` | Trimestres, últimos 12 meses, márgenes, apalancamiento, capitalización y múltiplos |
| `backend` · etapa `carteras` | Posiciones de 12 gestores conocidos (Buffett, Dalio, Ackman, Burry…) según sus formularios 13F de los últimos 8 trimestres |
| `backend/analisis` | Screening de calidad y valor por sector, riesgo y retorno, y exportación a JSON |
| `frontend` | Páginas de inicio, screening, riesgo y retorno, empresas, carteras de gestores y una ficha por empresa y por gestor |

## Requisitos

- Rust (estable), Python 3.12 o superior y Node 22 o superior.
- Un contacto para la SEC, que lo exige en cada solicitud: «Nombre correo@dominio.com».

## Uso rápido

```bash
# 1. Contacto para la SEC (no se versiona)
printf '[sec]\nuser_agent = "Nombre Apellido correo@dominio.com"\n' > backend/config.local.toml

# 2. Backend: descarga y calcula (~1 minuto) y exporta los datos del sitio
cd backend
cargo run --release
pip install -r analisis/requirements.txt
python -m analisis

# 3. Frontend: compila el sitio en frontend/dist
cd ../frontend
npm ci
npm run build
```

Opciones útiles del pipeline (`cd backend`):

```bash
cargo run --release -- precios sec           # solo esas etapas
cargo run --release -- --simbolos AAPL,MSFT  # modo parcial: escribe archivos *_parcial, para pruebas
cargo run --release -- --help                # etapas y opciones
```

Todos los parámetros (URLs, hilos, reintentos, rutas, métricas, umbrales) están en `backend/config.toml` y
`backend/analisis/config.toml`; no hay valores fijos en el código.

## Corrida diaria en GitHub

`.github/workflows/actualizacion-diaria.yml` corre de lunes a viernes a las 23:30 UTC (y a mano desde la pestaña
*Actions*): ejecuta el backend, compila el sitio y lo publica en GitHub Pages. Para activarlo:

1. Subir el repositorio a GitHub.
2. *Settings → Secrets and variables → Actions*: crear el secreto `SEC_USER_AGENT` con «Nombre correo@dominio.com».
3. *Settings → Pages → Source*: elegir **GitHub Actions**.

`.github/workflows/verificacion.yml` revisa formato, análisis estático y pruebas en cada push y pull request.

## Calidad y pruebas

```bash
cd backend
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --release
ruff check . && ruff format --check . && python -m unittest discover -s analisis/tests -t .

cd ../frontend
npx astro check
```

El contrato de datos entre backend y frontend está versionado y se comprueba en tres lugares: una prueba del
backend compara los campos exportados con los tipos del frontend, y el frontend valida la forma de los JSON al
compilar (un cambio incompatible falla el build con un mensaje claro).

## Datos y límites

- **Fuentes:** SEC EDGAR (dominio público) y Yahoo Finance. Revisar las condiciones de uso de Yahoo antes de
  publicar el sitio abiertamente.
- **Sesgo de supervivencia:** el universo son las empresas que hoy están en el índice.
- **Fundamentales reexpresados:** se usa la última versión de cada cifra; no sirven para simular qué se sabía en cada fecha.
- **Carteras (13F):** son una foto trimestral con hasta 45 días de retraso y solo incluyen acciones de EE. UU. (y algunas
  ETF y opciones): sin posiciones cortas, efectivo ni activos no cotizados. Los gestores se configuran en
  `backend/config.toml` (`[[carteras.gestores]]`). El enlace con las empresas del S&P 500 se hace por nombre.
- **Capitalización:** sale de las acciones de la portada del informe, verificadas con el balance o con el promedio
  ponderado de acciones diluidas. Algunas empresas con varias clases de acciones quedan sin valoración.
- Más detalle de los criterios de cálculo en `CLAUDE.md`.
