# Investigación (fase 2) — consultada el 2026-12-11

Marcas: **V** verificado en la fuente citada; **P** tomado de fuentes de la comunidad
(no oficiales); **NV** no verificado. Apple no publica un esquema de `export.xml`, así que lo
que sigue sobre su estructura es **P** hasta probar con un export real del iPhone de Tito.

## 1. Estructura del export de Apple Health
- **P** `export.zip` contiene `export.xml` (≈95 % del tamaño), `export_cda.xml` (datos
  clínicos, normalmente vacío), `workout-routes/*.gpx` y `electrocardiograms/*.csv`. El
  elemento raíz es `HealthData`. Fuente: [guía de aihealthexport](https://www.aihealthexport.com/guides/apple-health-xml-format).
- **P** `Record` lleva `type`, `sourceName`, `sourceVersion`, `device`, `unit`, `creationDate`,
  `startDate`, `endDate`, `value` y `MetadataEntry` hijos. `Workout` lleva
  `workoutActivityType`, `duration`, `durationUnit`, `totalDistance(+Unit)`,
  `totalEnergyBurned(+Unit)`, mismas fechas/fuente, y puede traer `WorkoutEvent`,
  `WorkoutRoute` y `WorkoutStatistics`. Fuente: modelos del paquete Go
  [opendroid/hk](https://beta.pkg.go.dev/github.com/opendroid/hk/export) y
  [healthkit-to-sqlite](https://github.com/jshrake/healthkit-to-sqlite). `WorkoutStatistics` no
  se pudo confirmar en esas fuentes: **NV** (se lee si está; si no, FC media/máx. quedan vacías).
- **P** Las fechas llevan desfase numérico (`2026-05-01 09:14:23 -0700`), ya soportadas por el
  lector de fechas de la fase 1.
- **P** Tamaño típico: 200–500 MB sin comprimir con 5 años de Apple Watch; 0,8–1,5 GB con 10+
  años. Por eso la lectura es por streaming y el análisis acotado.
- **NV** El nombre de `export.xml` cambia con el idioma del iPhone (se ha visto traducido).
  Decisión: no depender del nombre; se elige la entrada `.xml` de la carpeta raíz del zip cuya
  raíz sea `HealthData` y que no termine en `_cda.xml`.
- **NV** Los tipos que no conozcamos se ignoran y se cuentan como "no importados", sin error.

## 2. Tipos que se importan (identificadores de HealthKit)
| Registro Apple | Tipo Body OS | Granularidad |
|---|---|---|
| `HKQuantityTypeIdentifierRestingHeartRate` | `resting_heart_rate` | registro |
| `HKQuantityTypeIdentifierVO2Max` | `vo2max_estimate` | registro |
| `HKQuantityTypeIdentifierHeartRateVariabilitySDNN` | `hrv` (método `sdnn`) | registro |
| `HKQuantityTypeIdentifierBodyMass` | `body_mass` | registro |
| `HKQuantityTypeIdentifierHeartRate` | `heart_rate` | agregado diario (mín/media/máx) |
| `StepCount`, `DistanceWalkingRunning`, `ActiveEnergyBurned`, `AppleExerciseTime` | `steps`, `distance_walk_run`, `active_energy`, `exercise_time` | agregado diario por fuente |
| `HKCategoryTypeIdentifierSleepAnalysis` | `sleep` (nuevo) | noche por fuente |
| `Workout` | actividad | registro |
- **V** Los identificadores de VO2max, HRV SDNN y la semántica de las etapas de sueño están en
  la documentación de Apple: [vo2Max](https://developer.apple.com/documentation/healthkit/hkquantitytypeidentifier/vo2max) y
  [HKCategoryValueSleepAnalysis](https://developer.apple.com/documentation/healthkit/hkcategoryvaluesleepanalysis).
- **V** Sueño (Apple): cada muestra tiene **un solo valor**; `inBed` es el tiempo en cama y se
  solapa con las etapas detalladas (`awake`, `asleepCore`, `asleepDeep`, `asleepREM`,
  `asleepUnspecified`), que **no se solapan entre sí**. `asleep` está obsoleto. Con Apple Watch,
  `awake` solo aparece entre dos muestras de sueño. Disponible desde iOS 8 / watchOS 2.
- **V** HealthKit no tiene almacén en macOS (documentado en la fase 1): el archivo exportado
  es la única vía sin app iOS.

## 3. ZIP: riesgos y biblioteca
- Crate [`zip` 9.9.0](https://crates.io/crates/zip) (MIT, MSRV 1.89, verificado con
  `cargo info`). Se usará con `default-features = false` y solo `deflate`: sin cifrado, sin
  bzip2/zstd/lzma. Se lee el archivo **sin extraer nada a disco** (nunca se usan nombres de
  entrada como rutas): riesgos de *zip slip* no aplican.
- Riesgo de bomba de descompresión: no se confía en el tamaño declarado; se cuenta lo realmente
  descomprimido, con tope de producto y cancelación (igual que `Guarded` en la fase 1).

## 4. App iOS complementaria (solo alcance, no se construye)
Ver `ios-companion-scope.md`. Dato clave **V**: leer HealthKit exige una app iOS con el
permiso de lectura por tipo y el uso declarado; no hay acceso desde macOS.
