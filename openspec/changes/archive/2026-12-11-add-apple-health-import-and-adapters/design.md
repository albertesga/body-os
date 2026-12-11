# Design

## Adapter `apple_health_export`
- `sniff`: ZIP (`PK\x03\x04`) con una entrada `.xml` candidata, o XML cuya raíz sea
  `HealthData`. Detección **por contenido**, no por nombre (el nombre varía con el idioma, NV).
- Lectura: `zip::ZipArchive` sobre el archivo (sin extraer a disco; las rutas de las entradas
  no se usan nunca como rutas). Se elige la entrada `.xml` del primer nivel de carpeta que no
  acabe en `_cda.xml`; si hay más de una con raíz `HealthData`, error claro. Se lee con un
  `Guarded` que cuenta bytes **realmente** descomprimidos (tope 4 GiB), cancelación e hilado
  del SHA-256 del **archivo** elegido (no del contenido descomprimido).
- XML con `XmlEvents` (la misma capa segura de la fase 1: sin entidades definidas por el
  archivo, profundidad ≤ 64, nodo ≤ 1 MiB). Se atienden solo `Record` y `Workout`; el resto
  de elementos se saltan sin acumular memoria.
- Los `Record` de tipos que no importamos se cuentan como `ignorados` (no cuentan para el tope
  de registros relevantes) y se informan en el análisis ("N registros de tipos que Body OS no
  importa").
- Unidades: lista blanca existente (`count/min`, `mL/min·kg`, `ms`, `kg`, `lb`, `count`, `m`,
  `km`, `mi`, `kcal`, `kJ`, `min`). Unidad desconocida = registro rechazado y contado.
- Fuente = `sourceName` de cada registro (cada dispositivo es una serie; iPhone y Watch no se
  suman). El nombre de origen del lote es "Apple Health".
- `HeartRateVariabilitySDNN` → `hrv` con método `sdnn`. VO2max → `vo2max_estimate`.
- `Workout`: deporte = `workoutActivityType` sin el prefijo `HKWorkoutActivityType`; duración
  y energía/distancia de los atributos si existen; FC media/máx. de `WorkoutStatistics` solo si
  están (NV). Sin `workout-routes` (GPX) en esta fase.

## Sueño (`sleep`)
- Entrada: `Record type="HKCategoryTypeIdentifierSleepAnalysis"`, valor
  `HKCategoryValueSleepAnalysis{InBed|Awake|AsleepCore|AsleepDeep|AsleepREM|AsleepUnspecified}`;
  `Asleep` (obsoleto) se trata como `asleep_unspecified`.
- Por fuente, se funden los intervalos de cada categoría (la unión evita doble recuento si el
  archivo repite muestras). **Sesión** = muestras consecutivas con hueco ≤ 2 h (regla de
  producto, no fisiológica). La **noche** de una sesión es el día local de su **fin**
  (la mañana en que despiertas); si el mismo día terminan varias sesiones (siesta), se suman
  y la tarjeta lo indica ("incluye 2 sesiones").
- Se guarda por noche y fuente: `in_bed_s`, `asleep_s` (= core + deep + REM + unspecified),
  `core_s`, `deep_s`, `rem_s`, `unspecified_s`, `awake_s`, `sessions`. Si la fuente no da
  etapas, solo `asleep_s`/`in_bed_s`.
- No hay puntuación de sueño, ni "calidad", ni objetivo ni comparación con normas. Texto fijo:
  "Estimaciones del dispositivo. No diagnostican; ante problemas de sueño consulta a un
  profesional."
- Tabla `imported_sleep` (migración 0011): `UNIQUE(natural_key)` con
  `sl|night|source`; mismas reglas de solo-inserción y borrado por lote que 0010. Mismo
  valor = duplicado exacto; otro valor = conflicto (se conserva el original).

## Servicio y comandos
- Sin comandos nuevos. `pick_import_file` añade `zip` y `xml` al filtro del diálogo; el
  análisis despacha por contenido.
- `ImportResult`/`KindResult` ya son por `DataKind`: se añade `Sleep`. Vista previa de sueño:
  "7 h 12 min dormido · 1 h 40 min profundo…". `get_imported_series(sleep)` devuelve la serie
  de noches; `BatchesPanel` la muestra en tabla.
- `Prepared` gana `sleep: Vec<SleepNight>` dentro del mismo tope de 500 000 filas.

## Pantalla Fuentes
- Pestaña **Fuentes** (reemplaza el `<details>` actual): tarjetas por adapter con los campos
  del descriptor. La tarjeta de Apple Health muestra la guía: "En el iPhone: Salud → tu foto
  → Exportar todos los datos de salud → comparte el `.zip` con tu Mac" y el aviso de que el
  archivo puede tardar y pesar cientos de MB. Botón "Importar archivo" lleva a la pestaña
  Importar. Los no disponibles muestran el motivo y no tienen botón.
- Todos con `sync: off`; no hay interruptor de sincronización (no existe).

## Riesgos
- Sin export real a mano, el formato se apoya en fuentes P/NV: se prueba con ficheros
  sintéticos construidos con esa estructura y **hay que validarlo con un export real de Tito**
  (se avisa en el informe; nada se afirma como verificado).
- Memoria: la agregación diaria acota; un `export.xml` de 1,5 GB tarda minutos (se puede
  cancelar y se informa del progreso por bytes leídos).
