# Proyecto sp500

Datos y análisis del S&P 500, separado en dos proyectos dentro del mismo repositorio:

- `backend/`: pipeline en Rust que descarga y calcula los datos, y análisis en Python que los exporta en JSON.
- `frontend/`: sitio estático en Astro que muestra esos datos (screening, riesgo y retorno, empresas y una ficha por empresa).
- `.github/workflows/actualizacion-diaria.yml`: corrida diaria (lunes a viernes, 23:00 UTC) que ejecuta el backend, compila el frontend y lo publica en GitHub Pages.

Flujo: `backend` (cargo run) → `backend/output/*.csv` → `python -m analisis` → `backend/output/web/*.json` (contrato de datos) → `frontend` (`npm run build` copia los JSON a `frontend/src/data`) → `frontend/dist` (HTML estático).

## Backend (`backend/`)

Pipeline en Rust: un solo binario (`sp500`) con tres etapas:

- `precios` (`src/precios.rs`): precios diarios de 5 años y splits desde Yahoo Finance → `output/sp500_precios_5y.csv`, `output/sp500_splits.csv`; también la lista de empresas con sector (`output/sp500_empresas.csv`) y las referencias de mercado (`output/referencias.csv`: el índice `^GSPC` y la tasa `^IRX`, rendimiento anual en % de las letras del Tesoro a 13 semanas).
- `sec` (`src/sec/`): datos XBRL (`companyfacts`) de los 10-K y 10-Q desde SEC EDGAR → `output/sec_companyfacts.csv` (formato largo) y `output/sec_fundamentales.csv` (tabla ancha: una fila por empresa y período, una columna por métrica; las métricas, sus conceptos XBRL y los períodos se definen en `[fundamentales]` de `config.toml`).
- `indicadores` (`src/indicadores/`): calcula, sin descargar nada, `output/sp500_indicadores.csv` (trimestrales, TTM, márgenes, retornos, apalancamiento, crecimiento por empresa y trimestre fiscal) y `output/sp500_valoracion.csv` (una fila por empresa: capitalización, múltiplos y estadísticas de precio). Depende de `precios` y `sec`.
- `carteras` (`src/carteras/`): posiciones de los gestores de `[[carteras.gestores]]` según sus 13F-HR (SEC EDGAR, últimos `trimestres`) → `output/carteras.csv` (una fila por gestor, trimestre y título, ya sumadas las filas de sub-gestores). Corre después de `sec` (el límite de la SEC es por IP: dos etapas en paralelo sumarían ritmo). Solo se usan los 13F-HR originales; la tabla es el XML que no es `primary_doc.xml`.

Estructura:

- `src/main.rs`: orquestador; lee argumentos y llama a `pipeline::correr`.
- `src/pipeline.rs`: ordena las etapas por dependencias (`[pipeline]` en `config.toml`), corre en paralelo las independientes y detiene el pipeline si una etapa supera `max_fallidos`.
- `src/config.rs`, `src/simbolos.rs`: configuración y lista de empresas.
- `src/comun/`: cliente HTTP con ritmo y reintentos (`http`), escritura atómica (`salida`), opciones de línea de comandos, informe de etapa, formato de tiempo, consola (`consola`: banner, barras de progreso y reporte final) y registro (`registro`).
- `config.toml`: todos los parámetros del pipeline. El contacto que exige la SEC (`sec.user_agent`) va en `config.local.toml` (no se versiona; se superpone a `config.toml`) o en la variable de entorno `SEC_USER_AGENT` (en GitHub, el secreto del mismo nombre).

### Análisis y exportación (`backend/analisis/`, Python)

Requiere `pip install -r analisis/requirements.txt`. Parámetros en `analisis/config.toml`; las rutas de los CSV se leen de `config.toml`.

- `python -m analisis` (o `exportar`): calcula el screening de calidad y valor (percentiles dentro del sector por métrica, agrupadas en ejes de calidad y valor; puntaje = promedio ponderado) y las estadísticas de riesgo y retorno (retorno anualizado, volatilidad, Sharpe, caída máxima, beta, correlaciones), y escribe el contrato de datos en `output/web/` (`meta.json`, `empresas.json`, `mercado.json`, `fichas/<SIMBOLO>.json`) más `output/analisis/screening.csv` y `riesgo.csv`.
- Contrato de datos: versionado (`VERSION_CONTRATO` en `exportar.py`; el frontend lo comprueba al compilar). Un cambio incompatible exige subir la versión en los dos lados. Los JSON se escriben con `allow_nan=False`: un NaN que se escape rompe la exportación en vez de producir datos inválidos.
- Salida: igual que el pipeline, muestra banner, pasos con barra de avance y tiempo (si hay terminal) y un reporte final con detalles y avisos. Cada corrida escribe un log `log/analisis_<AAAAMMDD_HHMMSS>.log` (`[log]` en `analisis/config.toml`, conserva los últimos 30) con cada paso, las empresas con valores a revisar (`WARN`) y los errores con su traza. Código de salida 1 si algún paso falla.
- Carteras (`analisis/carteras.py`): empareja los emisores de los 13F con el S&P 500 **por nombre** (ambos lados se normalizan: sin puntuación, abreviaturas expandidas, sufijos y «FORMERLY …» fuera; los nombres cortados a ~30 caracteres aceptan el único S&P que los continúa) y une las clases de acciones de un emisor (Alphabet A y C). Calcula por gestor y trimestre pesos y cambios (nueva/aumentada/reducida/igual/vendida) comparando acciones con el trimestre anterior, ajustado por los splits del S&P 500 (`tolerancia_cambio`). El consenso (más repetidas, compras y ventas) solo cuenta gestores cuyo último 13F no es más antiguo que `max_antiguedad_dias` respecto del más reciente. Equivalencias manuales en `[carteras.alias]` de `analisis/config.toml`.
- Pruebas: `python -m unittest discover -s analisis/tests -t .` (desde `backend/`).
- Orden: primero el pipeline (`cargo run --release`) y después los análisis; los análisis no descargan nada.

## Frontend (`frontend/`, Astro estático)

- `src/pages/`: `index` (resumen), `screening`, `riesgo`, `empresas` (búsqueda y filtro por sector), `empresa/[simbolo]` (ficha; una página por empresa, generada con `getStaticPaths`), `carteras` (gestores, consenso, compras y ventas) y `cartera/[slug]` (una página por gestor). Las fichas de empresa muestran qué gestores la tienen. La sección de carteras aparece solo si el backend exportó `carteras.json` (`tiene_carteras` en `meta.json`).
- `src/lib/`: tipos del contrato (`tipos.ts`), carga de datos al compilar (`datos.ts`), formatos (`formato.ts`), definición de columnas (`columnas.ts`) y especificaciones de los gráficos de Plotly (`graficos.ts`). Los gráficos se dibujan en el navegador (`components/Grafico.astro`) cuando entran en pantalla.
- Toda la lógica de cálculo vive en el backend; el frontend solo presenta (y calcula medianas por sector y comparables al compilar).
- Comandos (desde `frontend/`): `npm ci`, `npm run build` (copia los datos, comprueba tipos con `astro check` y compila a `dist/`), `npm run dev` (desarrollo; hay que detenerlo al terminar). Para publicar bajo un subdirectorio se definen `SITE_URL` y `SITE_BASE` (lo hace el workflow).
- El sitio es estático: no hay servidor ni base de datos; cada corrida diaria vuelve a generar todas las páginas.
- Descarga de datos: las tablas con `descargable` exportan a CSV las filas visibles (con búsqueda aplicada); `/datos/empresas.json` trae todas las empresas (`public/datos` lo copia `scripts/copiar-datos.mjs`; no se versiona).
- Presentación: tema claro por defecto, con un botón en la barra para elegir claro, oscuro o automático (sigue al sistema); la elección se guarda en `localStorage` y se aplica antes de pintar para evitar el parpadeo. Los colores se definen una sola vez con `light-dark()` en `global.css`, y los gráficos de Plotly leen el tema en `Grafico.astro` y se repintan al cambiarlo (evento `tema-cambiado`), diseño adaptable a móvil (puntos de quiebre en `styles/global.css`) y página 404.
- Contrato de datos: `src/lib/validar.ts` comprueba la forma de los JSON al compilar (un cambio incompatible falla el build con un mensaje claro) y `backend/analisis/tests/test_contrato.py` compara los campos exportados con `src/lib/tipos.ts`. Al agregar o quitar un campo hay que cambiar `exportar.py`, `tipos.ts` y `validar.ts` juntos.

### Corrida diaria en GitHub Actions

- Secreto requerido: `SEC_USER_AGENT` con «Nombre correo@dominio.com» (Settings > Secrets and variables > Actions). Pages debe estar en Settings > Pages > Source: GitHub Actions.
- Riesgo conocido: Yahoo Finance puede limitar o bloquear las IP de los runners de GitHub; si la etapa `precios` falla, el workflow se detiene y el sitio publicado anterior se conserva.
- El log de cada corrida se sube como artefacto (`log`, 14 días).

## Calidad del código

- Rust (`backend/`): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test --release` (formato en `rustfmt.toml`, ancho 120).
- Python (`backend/`): `ruff check .`, `ruff format --check .` y las pruebas de `analisis/tests` (configuración en `pyproject.toml`).
- Frontend (`frontend/`): `npx astro check`.
- `.github/workflows/verificacion.yml` ejecuta todo esto en cada push y pull request; `.github/dependabot.yml` propone actualizaciones semanales. Antes de dar un cambio por terminado se corren estas verificaciones.
- `README.md` es la guía para personas; este archivo describe criterios y decisiones.

## Prioridades

Este proyecto debe priorizar, en este orden de importancia cuando haya conflicto:

1. **Fiabilidad del análisis.** Los datos se usan para tomar decisiones; un dato incorrecto es peor que un dato faltante.
2. **Consistencia de datos.** Mismo esquema, formato y criterios en todas las ejecuciones y entre símbolos.
3. **Performance.** Descargas y procesamiento lo más rápidos posible dentro de los límites de las fuentes.

### Fiabilidad
- Nunca descartar ni alterar datos en silencio. Todo filtro u omisión debe ser explícito, estar documentado y poder contarse (hoy: días sin cierre en precios, hechos no numéricos y formularios fuera de `formularios` en la SEC).
- Los fallos se informan al final con el símbolo y la causa; un símbolo fallido no debe pasar por completo.
- Escribir archivos de forma que una ejecución interrumpida no deje datos truncados o mezclados con una corrida anterior (archivo parcial + renombrar).
- No inventar ni rellenar valores (sin interpolar, sin ceros por faltantes): un campo vacío es un campo desconocido.
- Verificar con datos reales tras cada cambio: conteo de filas, primeras y últimas filas, y comparación con la salida anterior cuando el cambio no debería alterarla.

### Consistencia
- Esquema de columnas fijo y encabezado igual en cada corrida; cambiarlo es un cambio incompatible y debe avisarse.
- Salida determinista: mismo orden (símbolo y fecha), mismas fechas ISO (`formato_fecha`), mismos decimales (`decimales`).
- Normalización de símbolos en un solo lugar y con la misma regla (`BRK.B` ↔ `BRK-B`).
- Los símbolos de las dos fuentes deben poder cruzarse por `Symbol`.

### Performance
- Medir antes de optimizar y reportar el tiempo total de cada programa (ya lo imprimen).
- Respetar los límites de las fuentes por encima de la velocidad: la SEC permite 10 solicitudes por segundo (se usa 8) y exige identificarse con `user_agent`. Un bloqueo cuesta más que la velocidad ganada.
- Concurrencia con hilos y cliente HTTP compartido (conexiones reutilizadas, HTTP/2, gzip); escribir los resultados a medida que llegan, sin acumular todo en memoria.
- Compilar y medir siempre con `--release`.

## Convenciones

- **Sin valores en duro:** URLs, hilos, reintentos, esperas, rutas, rangos y formatos van en `config.toml`. Una clave nueva se agrega en `src/config.rs` y en `config.toml` a la vez; la configuración rechaza claves desconocidas.
- `--config otra.toml` usa otro archivo; `--simbolos A,B`, `--limite N` y `--anios N` sobrescriben la configuración en todas las etapas. **Modo parcial:** con `--simbolos` o `--limite` todas las etapas leen y escriben archivos con el sufijo `_parcial` (p. ej. `sp500_precios_5y_parcial.csv`) y los CSV completos no se tocan. Una etapa en modo parcial lee los `_parcial` de las demás, así que `indicadores` necesita antes una corrida parcial de `precios` y `sec`. Solo para pruebas.
- No enviar el `user_agent` de la SEC (nombre y correo) a servicios que no sean sec.gov.
- Código y comentarios en español, con el encabezado de autor y fecha de los archivos nuevos; comentarios breves, solo el porqué.
- Ejecutar (desde `backend/`): `cargo run --release` (todo el pipeline) o `cargo run --release -- precios sec` (solo esas etapas; las dependencias no elegidas se dan por cumplidas). Pruebas: `cargo test --release`. En Windows no se puede recompilar un `.exe` mientras corre: usar otra carpeta con `--target-dir` si hace falta.
- Cada etapa expone `ejecutar(cfg, opciones) -> Resultado<Informe>`; una etapa nueva se registra en `src/pipeline.rs` y en `[[pipeline.etapas]]`. La lógica pura (cálculos, filtros) va en funciones con pruebas junto al código.
- **Log por corrida** en `backend/log/` (`[log]` en `config.toml`): `sp500_<AAAAMMDD_HHMMSS>[_parcial].log`, una línea por evento con nivel (`INFO`/`WARN`/`ERROR`) y etapa. Incluye los argumentos, el resultado de cada símbolo, cada intento fallido de una solicitud (con la URL), los símbolos omitidos o sin capitalización, los errores fatales y los pánicos. Para revisar una corrida: `grep -E "WARN|ERROR" log/<archivo>.log`. Un evento nuevo se registra con `registro::info/aviso/error(etapa, mensaje)`. `log/` no se versiona; al iniciar una corrida se borran los más antiguos y quedan los últimos `conservar` (30; 0 = sin límite).
- **Consola:** la salida por terminal es solo presentación (barras por etapa si hay terminal, líneas simples si se redirige); el detalle técnico va al log. Cada etapa devuelve en su `Informe` el `detalle` y los `avisos` que muestra el reporte final.
- Todos los CSV de salida van en `backend/output/` (las rutas están en `backend/config.toml`; la carpeta se crea sola) y los logs en `backend/log/`; el repositorio solo versiona código y configuración. Los nombres de archivo de este documento se refieren a esa carpeta.
- No versionar datos ni secretos: `output/`, `log/`, `config.local.toml`, `frontend/src/data` y `frontend/dist` están en `.gitignore`.
- **Cuidado al interpretar los análisis:** el universo son las empresas actuales del índice (sesgo de supervivencia); los fundamentales son los últimos reexpresados (no point-in-time); las 56 empresas sin capitalización no tienen valor ni puntaje; la deuda neta solo considera deuda de largo plazo no corriente. Los valores extremos se marcan en la columna "Revisar" del screening (umbrales en `[alertas]` de `analisis/config.toml`) y conviene revisarlos antes de confiar en el puntaje.
- Los CSV de salida y `target/` son regenerables; no son parte del código. Todos los CSV se escriben de forma atómica (`comun::salida::Atomico`): el archivo anterior se conserva si la etapa falla.

## Notas de los datos

- **Precios:** `AdjClose` está ajustado por dividendos y splits a la fecha de descarga; los valores históricos cambian si hay nuevos eventos corporativos. Redescargar para analizar siempre con una sola versión.
- **Fundamentales (`sec_fundamentales.csv`):**
  - `PeriodType` es `Q` (3 meses), `6M`, `9M` o `FY` según la duración del hecho. Las cifras son las que reporta la empresa; **no hay Q4 ni trimestres derivados** (Q4 = FY − 9M se calcula en el análisis). El flujo de caja de los 10-Q existe solo acumulado (6M, 9M), por eso queda vacío en `Q`.
  - Los saldos (balance) se unen a la fila por la fecha de cierre.
  - Para cada período se usa el primer concepto de la lista de la métrica que tenga dato; las empresas usan etiquetas XBRL distintas, y la cobertura varía por métrica (p. ej. `TotalLiabilities` y `Inventory` no la reportan todas). Vacío = no reportado, nunca cero.
  - Si un hecho se reexpresó, se usa el más recientemente presentado (`Filed` máximo). El uso previsto es análisis de fundamentales de los últimos 5 años, no backtesting, así que no se conserva la versión original de cada cifra.
  - Solo se incluyen períodos que terminan dentro de la ventana de `anios`; los anteriores quedarían incompletos.
- **Indicadores (`sp500_indicadores.csv`):**
  - Todo sale de los acumulados reportados. TTM = FY previo − acumulado previo + acumulado actual; Q4 = FY − 9M; Q2 y Q3 usan el trimestre reportado si existe (y si no, la diferencia de acumulados). No se interpola ni se estima.
  - Los bancos no reportan «ingresos»: se usan los ingresos netos por intereses más los no financieros (`NetInterestIncome` + `NoninterestIncome`). Los cierres fiscales son solo los períodos anuales con estado de resultados que caen en la fecha de cierre habitual (Amazon presenta flujos de 12 meses móviles en cada 10-Q, que no son cierres).
  - Las métricas de calidad incluyen alternativas que casi toda empresa tiene (`NetMargin`, `PretaxMargin`, `EquityToAssets`, crecimiento de la utilidad neta, estabilidad del margen neto) para no dejar sin puntaje a quien no reporta utilidad operativa (p. ej. Lilly, bancos).
  - Un ratio queda vacío si el denominador es nulo, negativo o falta; los cambios interanuales, si la base es ≤ 0.
  - El primer año fiscal de la ventana no tiene TTM ni interanual en los trimestres Q1–Q3 (falta el año previo). Los trimestres se ubican por la fecha de cierre del año fiscal (`posiciones` y `tolerancia_dias`).
  - Deuda total (`TotalDebt`) = deuda de largo plazo + porción corriente (sin contarla dos veces: el concepto «total» ya la incluye) + arrendamientos financieros; los operativos no se suman porque su costo ya está descontado en el EBITDA. `NetDebt` = deuda total − efectivo, `EV` = capitalización + deuda neta y `DebtToEquity` usan la deuda total. Se toma el primer concepto disponible de cada componente, así que a una empresa que reporte la deuda corriente en varios conceptos puede faltarle alguno.
  - Símbolos con historia corta (p. ej. `XOM`, `HONA`, `VYLR`, por reorganizaciones y spin-offs con CIK nuevo) no tienen año fiscal completo y quedan fuera de indicadores y valoración.
- **Precios con huecos tras un split:** Yahoo puede devolver cierres vacíos después de un split (caso SNDK, 2026-11-20); esas sesiones se omiten y el símbolo queda con el último precio anterior. El factor de splits de la valoración no tiene límite superior de fecha porque Yahoo ajusta los precios por todos sus splits, incluso posteriores a la última barra con precio. El reporte de `precios` y la columna "Revisar" del screening marcan los símbolos con precio desactualizado.
- **Carteras 13F (`carteras.csv`):**
  - Es una foto trimestral con hasta 45 días de retraso y solo trae acciones de EE. UU. (y algunas ETF y opciones): sin posiciones cortas, efectivo, bonos ni activos no cotizados. Las opciones (`PutCall`) no cuentan como posiciones.
  - Algunos gestores (Baupost, Duquesne) siguen informando el valor en miles de dólares aunque la SEC pide dólares: se detecta por el precio mediano implícito (valor/acciones) y se corrige (`precio_minimo_mediano`). Antes de 2023 el valor estaba siempre en miles.
  - Un gestor sin 13F reciente (Pershing Square, Scion y Greenlight al escribir esto) se muestra con aviso y no entra en el consenso. Greenlight puede estar presentando con otra entidad.
  - El nombre del 13F viene en mayúsculas y cortado: el emparejamiento con el S&P 500 puede fallar; los casos conocidos se corrigen con abreviaturas o alias. `pct_sp500` de cada gestor indica qué parte de su valor se pudo emparejar.
- **Valoración (`sp500_valoracion.csv`):**
  - Capitalización = último `Close` (ya ajustado por splits) × acciones, llevadas a la base actual con todos los splits posteriores a la presentación del informe.
  - Fuente de las acciones (`SharesCheck`): la **portada** del último informe se acepta (`ok`) si la respalda el balance (misma presentación) **o** el promedio ponderado de acciones diluidas del último trimestre; el balance a veces cuenta acciones emitidas y no en circulación, por eso el promedio diluido es un segundo testigo (también se acepta reescalado ×1.000 o ×1.000.000: hay empresas que lo informan en millones). `sin_verificar`: ningún otro dato; `inconsistente`: los datos discrepan (capitalización vacía); `promedio_diluido`: no hay portada (típico de varias clases de acciones) y se usa el promedio diluido, que coincide con la portada dentro de ±2 % en la mayoría de los casos y se acepta solo si el P/S es verosímil (`ps_min`–`ps_max`); `sin_acciones`: no hay ningún dato.
  - Una empresa con varias clases se valora con el precio de una sola clase.
  - Beta y correlación se calculan frente al **S&P 500 real (`^GSPC`)**; si no está disponible se usa el promedio simple de las acciones del universo. La tasa libre de riesgo del Sharpe es el promedio del período de `^IRX` (`tasa_libre_modo` en `analisis/config.toml`; si falta, `tasa_libre_fija`). El sitio muestra qué referencia y qué tasa se usaron.
  - Retornos y volatilidad usan `AdjClose` (incluye dividendos); máximos y mínimos de 52 semanas, `Close`. `AdjClose` varía en la 6.ª cifra significativa entre descargas por el redondeo de Yahoo.
- **SEC (`sec_companyfacts.csv`):** una misma cifra aparece en varias filas porque los informes repiten períodos anteriores. `Accession`, `Filed` y `Frame` permiten distinguir y deduplicar; no sumar filas sin deduplicar antes.
