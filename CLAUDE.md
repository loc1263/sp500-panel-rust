# Proyecto sp500

Pipeline en Rust que descarga y calcula datos del S&P 500 para análisis. Un solo binario (`sp500`) con tres etapas:

- `precios` (`src/precios.rs`): precios diarios de 5 años y splits desde Yahoo Finance → `sp500_precios_5y.csv`, `sp500_splits.csv`.
- `sec` (`src/sec/`): datos XBRL (`companyfacts`) de los 10-K y 10-Q desde SEC EDGAR → `sec_companyfacts.csv` (formato largo) y `sec_fundamentales.csv` (tabla ancha: una fila por empresa y período, una columna por métrica; las métricas, sus conceptos XBRL y los períodos se definen en `[fundamentales]` de `config.toml`).
- `indicadores` (`src/indicadores/`): calcula, sin descargar nada, `sp500_indicadores.csv` (trimestrales, TTM, márgenes, retornos, apalancamiento, crecimiento por empresa y trimestre fiscal) y `sp500_valoracion.csv` (una fila por empresa: capitalización, múltiplos y estadísticas de precio). Depende de `precios` y `sec`.

Estructura:

- `src/main.rs`: orquestador; lee argumentos y llama a `pipeline::correr`.
- `src/pipeline.rs`: ordena las etapas por dependencias (`[pipeline]` en `config.toml`), corre en paralelo las independientes y detiene el pipeline si una etapa supera `max_fallidos`.
- `src/config.rs`, `src/simbolos.rs`: configuración y lista de símbolos.
- `src/comun/`: cliente HTTP con ritmo y reintentos (`http`), escritura atómica (`salida`), opciones de línea de comandos, informe de etapa, formato de tiempo, consola (`consola`: banner, barras de progreso y reporte final) y registro (`registro`).
- `config.toml`: todos los parámetros del proyecto.

## Análisis (Python)

`analisis/` contiene los análisis sobre los CSV de `output/` (requiere `pip install -r analisis/requirements.txt`). Parámetros en `analisis/config.toml`; las rutas de los CSV se leen de `config.toml`. Salida en `output/analisis/` (HTML autocontenido con gráficos Plotly y CSV).

- `python -m analisis screening`: calidad y valor. Percentiles dentro del sector por métrica, agrupadas en ejes de calidad y valor; puntaje = promedio ponderado.
- `python -m analisis riesgo`: retorno anualizado, volatilidad, Sharpe, caída máxima, beta y correlaciones.
- `python -m analisis ficha AAPL MSFT`: ficha de una o más empresas (valoración, calidad, precio, riesgo, fundamentales y comparables).
- `python -m analisis todo`: screening y riesgo. Pruebas: `python -m unittest analisis.tests.test_calculos`.
- Orden: primero el pipeline (`cargo run --release`) y después los análisis; los análisis no descargan nada.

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
- Ejecutar: `cargo run --release` (todo el pipeline) o `cargo run --release -- precios sec` (solo esas etapas; las dependencias no elegidas se dan por cumplidas). Pruebas: `cargo test --release`. En Windows no se puede recompilar un `.exe` mientras corre: usar otra carpeta con `--target-dir` si hace falta.
- Cada etapa expone `ejecutar(cfg, opciones) -> Resultado<Informe>`; una etapa nueva se registra en `src/pipeline.rs` y en `[[pipeline.etapas]]`. La lógica pura (cálculos, filtros) va en funciones con pruebas junto al código.
- **Log por corrida** en `log/` (`[log]` en `config.toml`): `sp500_<AAAAMMDD_HHMMSS>[_parcial].log`, una línea por evento con nivel (`INFO`/`WARN`/`ERROR`) y etapa. Incluye los argumentos, el resultado de cada símbolo, cada intento fallido de una solicitud (con la URL), los símbolos omitidos o sin capitalización, los errores fatales y los pánicos. Para revisar una corrida: `grep -E "WARN|ERROR" log/<archivo>.log`. Un evento nuevo se registra con `registro::info/aviso/error(etapa, mensaje)`. `log/` no se versiona; al iniciar una corrida se borran los más antiguos y quedan los últimos `conservar` (30; 0 = sin límite).
- **Consola:** la salida por terminal es solo presentación (barras por etapa si hay terminal, líneas simples si se redirige); el detalle técnico va al log. Cada etapa devuelve en su `Informe` el `detalle` y los `avisos` que muestra el reporte final.
- Todos los CSV de salida van en `output/` (las rutas están en `config.toml`; la carpeta se crea sola) y los logs en `log/`; la raíz del proyecto solo contiene código y configuración. Los nombres de archivo de este documento se refieren a esa carpeta.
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
  - Un ratio queda vacío si el denominador es nulo, negativo o falta; los cambios interanuales, si la base es ≤ 0.
  - El primer año fiscal de la ventana no tiene TTM ni interanual en los trimestres Q1–Q3 (falta el año previo). Los trimestres se ubican por la fecha de cierre del año fiscal (`posiciones` y `tolerancia_dias`).
  - `NetDebt` y `EV_Simplified` usan solo la deuda de largo plazo no corriente: no incluyen la porción corriente ni arrendamientos. `DebtToEquity` también.
  - Símbolos con historia corta (p. ej. `XOM`, `HONA`, `VYLR`, por reorganizaciones y spin-offs con CIK nuevo) no tienen año fiscal completo y quedan fuera de indicadores y valoración.
- **Precios con huecos tras un split:** Yahoo puede devolver cierres vacíos después de un split (caso SNDK, 2026-11-20); esas sesiones se omiten y el símbolo queda con el último precio anterior. El factor de splits de la valoración no tiene límite superior de fecha porque Yahoo ajusta los precios por todos sus splits, incluso posteriores a la última barra con precio. El reporte de `precios` y la columna "Revisar" del screening marcan los símbolos con precio desactualizado.
- **Valoración (`sp500_valoracion.csv`):**
  - Capitalización = último `Close` (ya ajustado por splits) × acciones de la portada del último informe, llevadas a la base actual con los splits posteriores a su fecha de presentación.
  - `SharesCheck`: `ok` (las acciones de la portada coinciden con las del balance dentro de `tolerancia_acciones`), `sin_verificar` (no hay dato de balance), `inconsistente` (difieren: capitalización y múltiplos quedan vacíos) y `sin_acciones` (no hay dato; típico de empresas con varias clases de acciones). Interpretar con cautela los `sin_verificar`.
  - Una empresa con varias clases se valora con el precio de una sola clase.
  - Retornos y volatilidad usan `AdjClose` (incluye dividendos); máximos y mínimos de 52 semanas, `Close`. `AdjClose` varía en la 6.ª cifra significativa entre descargas por el redondeo de Yahoo.
- **SEC (`sec_companyfacts.csv`):** una misma cifra aparece en varias filas porque los informes repiten períodos anteriores. `Accession`, `Filed` y `Frame` permiten distinguir y deduplicar; no sumar filas sin deduplicar antes.
