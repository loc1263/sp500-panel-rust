# Proyecto sp500_precios

Programas en Rust que descargan datos del S&P 500 para análisis:

- `src/main.rs` (`sp500_precios`): precios diarios de 5 años desde Yahoo Finance → `sp500_precios_5y.csv`.
- `src/bin/sec_edgar.rs` (`sec_edgar`): datos XBRL (`companyfacts`) de los 10-K y 10-Q desde SEC EDGAR → `sec_companyfacts.csv`.
  También genera `sec_fundamentales.csv`: tabla ancha (una fila por empresa y período, una columna por métrica) para analizar fundamentales. Las métricas, sus conceptos XBRL y los períodos se definen en `config.toml` (`[fundamentales]`).
- `src/lib.rs`: configuración, lista de símbolos y tipo `Resultado` compartidos.
- `config.toml`: todos los parámetros del proyecto.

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

- **Sin valores en duro:** URLs, hilos, reintentos, esperas, rutas, rangos y formatos van en `config.toml`. Una clave nueva se agrega en `src/lib.rs` y en `config.toml` a la vez; la configuración rechaza claves desconocidas.
- `--config otra.toml` usa otro archivo; las opciones de línea de comandos de `sec_edgar` (`--anios`, `--limite`, `--simbolos`, `--salida`) sobrescriben la configuración.
- No enviar el `user_agent` de la SEC (nombre y correo) a servicios que no sean sec.gov.
- Código y comentarios en español, con el encabezado de autor y fecha de los archivos nuevos; comentarios breves, solo el porqué.
- Ejecutar: `cargo run --release` (precios) y `cargo run --release --bin sec_edgar` (SEC). En Windows no se puede recompilar un `.exe` mientras corre: usar otra carpeta con `--target-dir` si hace falta.
- Los CSV de salida y `target/` son regenerables; no son parte del código.

## Notas de los datos

- **Precios:** `AdjClose` está ajustado por dividendos y splits a la fecha de descarga; los valores históricos cambian si hay nuevos eventos corporativos. Redescargar para analizar siempre con una sola versión.
- **Fundamentales (`sec_fundamentales.csv`):**
  - `PeriodType` es `Q` (3 meses), `6M`, `9M` o `FY` según la duración del hecho. Las cifras son las que reporta la empresa; **no hay Q4 ni trimestres derivados** (Q4 = FY − 9M se calcula en el análisis). El flujo de caja de los 10-Q existe solo acumulado (6M, 9M), por eso queda vacío en `Q`.
  - Los saldos (balance) se unen a la fila por la fecha de cierre.
  - Para cada período se usa el primer concepto de la lista de la métrica que tenga dato; las empresas usan etiquetas XBRL distintas, y la cobertura varía por métrica (p. ej. `TotalLiabilities` y `Inventory` no la reportan todas). Vacío = no reportado, nunca cero.
  - Si un hecho se reexpresó, se usa el más recientemente presentado (`Filed` máximo). El uso previsto es análisis de fundamentales de los últimos 5 años, no backtesting, así que no se conserva la versión original de cada cifra.
  - Solo se incluyen períodos que terminan dentro de la ventana de `anios`; los anteriores quedarían incompletos.
- **SEC (`sec_companyfacts.csv`):** una misma cifra aparece en varias filas porque los informes repiten períodos anteriores. `Accession`, `Filed` y `Frame` permiten distinguir y deduplicar; no sumar filas sin deduplicar antes.
