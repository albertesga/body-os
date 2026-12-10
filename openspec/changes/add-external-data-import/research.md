# Investigación técnica: fuentes externas (prompt 10)

Consulta: 2026-12-10. Solo fuentes oficiales salvo que se indique. Marcas:
**V** verificado en la fuente oficial citada; **P** verificado solo en parte;
**NV** no verificado (fuente secundaria o inferencia; no tomar como hecho).

## 1. Apple Health y Apple Watch

### 1.1 HealthKit en macOS (app Tauri de escritorio)

- **V** HealthKit existe como framework en macOS 13+, pero el Mac **no tiene copia del
  almacén**: "they can't read or write HealthKit data, and calls to isHealthDataAvailable()
  return false". iPhone, Apple Watch, visionOS e iPadOS 17+ sí tienen almacén propio y se
  sincronizan entre ellos. Fuente: [About the HealthKit framework](https://developer.apple.com/documentation/healthkit/about-the-healthkit-framework)
  (sección "Syncing data between devices").
- Conclusión: **no hay conexión directa posible** desde Body OS en el Mac. No se implementa
  ningún adapter "HealthKit" en escritorio.

### 1.2 Exportación manual de Apple Health (opción A)

- **V** La app Salud permite "Exportar todos los datos de salud" en formato XML desde el perfil.
  Fuente: [Guía de uso del iPhone: compartir datos de salud](https://support.apple.com/guide/iphone/share-your-health-data-iph5ede58c3d/15.0/ios).
- **NV** Estructura del archivo: Apple **no documenta** el formato. Por exportaciones reales
  conocidas, es un ZIP (`export.zip`) con `apple_health_export/export.xml`
  (`<HealthData>` con `<Record type="HKQuantityTypeIdentifier…" unit value startDate endDate
  sourceName …/>`, `<Workout workoutActivityType … duration durationUnit>` con hijos
  `<WorkoutStatistics type sum average unit/>`, `<ActivitySummary/>`), `export_cda.xml` y
  `workout-routes/*.gpx`. Las fechas llevan desfase (`2026-01-05 07:30:00 +0100`). Contiene
  un DOCTYPE con DTD interna. Por eso el parser es tolerante: atributos desconocidos se
  ignoran, tipos desconocidos se cuentan y se omiten, y se probará con la exportación real
  de Tito antes de darlo por bueno.
- Los identificadores de tipo sí son oficiales (**V**,
  [Data types](https://developer.apple.com/documentation/healthkit/data-types)):

| Métrica del prompt | Identificador HealthKit | Unidad Body OS |
|---|---|---|
| Frecuencia cardíaca | `HKQuantityTypeIdentifierHeartRate` | bpm |
| FC en reposo | `HKQuantityTypeIdentifierRestingHeartRate` | bpm |
| VO2max estimado | `HKQuantityTypeIdentifierVO2Max` | ml/kg/min |
| HRV | `HKQuantityTypeIdentifierHeartRateVariabilitySDNN` (SDNN) | ms |
| Pasos | `HKQuantityTypeIdentifierStepCount` | pasos |
| Distancia caminando y corriendo | `HKQuantityTypeIdentifierDistanceWalkingRunning` | m |
| Running workouts | `HKWorkoutActivityTypeRunning` en `<Workout>` | s, m, J |
| Calorías activas | `HKQuantityTypeIdentifierActiveEnergyBurned` | J (UI: kcal) |
| Tiempo de ejercicio | `HKQuantityTypeIdentifierAppleExerciseTime` | s |
| Sueño (opcional) | `HKCategoryTypeIdentifierSleepAnalysis` | s por fase |
| Peso (extra, para comparar) | `HKQuantityTypeIdentifierBodyMass` | kg |

- **V** VO2max de Apple Watch: estimación submáxima a partir de la respuesta de la FC en
  caminata, carrera o senderismo al aire libre, rango 14–60 ml/kg/min, requiere ≥ 1 día de uso
  y no se genera en el primer entrenamiento. Fuente:
  [vo2Max](https://developer.apple.com/documentation/healthkit/hkquantitytypeidentifier/vo2max).
  Body OS lo trata como **estimación de wearable**, nunca como VO2max de laboratorio (ya
  existe `vo2max-wearable` separado de `vo2max-lab` en evaluaciones).
- **V** HealthKit expone la HRV como **SDNN** (`HeartRateVariabilitySDNN`).
- **NV** Qué método usa cada otro dispositivo (se suele citar RMSSD en varios wearables, sin
  verificar aquí). Por eso Body OS guarda el método con cada dato y nunca mezcla SDNN con RMSSD.

### 1.3 App iOS complementaria con HealthKit (opción B)

- **V** HealthKit solo tiene almacén en iPhone/Watch/iPad/visionOS (1.1), así que una app iOS
  propia es la única vía oficial de lectura automática.
- **V** Requisitos de Apple para apps con HealthKit: permiso explícito por tipo, pedir solo
  lo esencial, textos de propósito, declarar prácticas de privacidad en App Store Connect,
  cumplir la guía 5.1.3; los datos de salud no pueden usarse para publicidad ni venderse.
  Fuente: [HealthKit para desarrolladores](https://developer.apple.com/healthkit/).
- **V** Sin suscripción al Apple Developer Program, el "Personal Team" de Xcode permite
  instalar en dispositivos propios con perfiles que **caducan a los 7 días**; distribuir y
  las capacidades avanzadas requieren el programa. Fuente:
  [About your developer account](https://developer.apple.com/help/account/basics/about-your-developer-account).
  **NV**: precio anual del programa y si HealthKit funciona con Personal Team (la página no
  lo dice).
- Alcance futuro propuesto (no se construye ahora): app iOS mínima en Swift que lee los tipos
  de la tabla 1.2 con permiso por tipo y **exporta un archivo `body-os-import/v1` (JSON)**
  por la hoja de compartir (AirDrop, Archivos). Body OS lo importa con el adapter JSON de este
  change. Sin servidor, sin cuenta y sin red. Esfuerzo estimado: un change propio (Xcode,
  firma, permisos, tests en dispositivo). Sincronización automática por red local queda
  fuera hasta una decisión explícita (CLAUDE.md: sin red por defecto).

### 1.4 App watchOS y otros mecanismos (opción C)

- **V** Apple Watch tiene almacén propio que se sincroniza con el iPhone (1.1). Una app watchOS
  no aporta acceso desde el Mac; solo tendría sentido para registrar entrenamientos en el
  reloj. Fuera de alcance.
- **NV** No hay API pública de Apple Watch ni de iCloud Health para apps de escritorio de
  terceros: no se encontró documentación oficial que la ofrezca. Se descarta.
- Mecanismo oficial real: exportación XML (A) y app iOS propia (B). Nada más.

## 2. Otros dispositivos y servicios

| Servicio | API pública | Auth | Coste | Límites | Condiciones | Datos | Viabilidad | Riesgo mantenimiento |
|---|---|---|---|---|---|---|---|---|
| **Garmin** | Sí. Connect Developer Program con nivel **Personal** (clave propia) y **Business** (Starter/Enterprise) — **V** [overview](https://developer.garmin.com/gc-developer-program/overview) | Personal: clave y tokens desde Garmin Connect (**P**: método exacto no documentado en la página); Business: solicitud aprobada | Programa sin cuotas; algunas métricas pueden exigir licencia o pedido mínimo para uso comercial — **V** [FAQ](https://developer.garmin.com/gc-developer-program/program-faq) | Personal: solo *pull*; Starter: solo *push*, sin histórico, usuarios limitados — **V** | Business "only for business use" — **V** | Actividad JSON y **.FIT**, salud JSON (pasos, sueño, FC, estrés, Body Battery, composición, SpO2…) — **V** [Health API](https://developer.garmin.com/gc-developer-program/health-api) | Media: la clave Personal encaja con una app local de un usuario, pero exigiría guardar credenciales y red | Alto: programa cerrado 7 meses en 2026 (**NV**, [the5krunner](https://the5krunner.com/2026/10/22/garmin-personal-api/)); métricas como VO2max podrían faltar en los FIT de la API (**NV**) |
| **Polar** | Sí, AccessLink v3 — **V** [AccessLink](https://www.polar.com/accesslink-api/) | OAuth2; cliente en portal con cuenta Polar Flow | No indicado (**NV**) | 15 min: 500 + 20×usuarios; 24 h: 5000 + 100×usuarios — **V** | Licencia limitada AccessLink (no leída entera, **NV**) | Ejercicios (FIT/TCX/GPX, últimos 30 días), actividad diaria, FC continua, sueño, Nightly Recharge, cardio load — **V** | Media: OAuth exige servidor de redirección o loopback; datos solo de 30 días | Medio |
| **Fitbit / Google** | Fitbit Web API **apagada el 2026-11-02** (HTTP 410); sustituta: Google Health API v4 — **V** [About](https://developers.google.com/health/about) | Google OAuth 2.0; todos los scopes **Restricted** con revisión de privacidad y seguridad — **V** | No indicado | No indicado | Revisión obligatoria | Datos de Fitbit y Pixel Watch, flujo reconciliado, intradía — **V** | Baja para una app local sin backend (revisión Restricted) | Alto: API recién cambiada, avisos de cambios |
| **Whoop** | Sí, API v2 — **V** [API](https://developer.whoop.com/api/) | OAuth2 (scopes `read:recovery`, `read:sleep`, `read:workout`, `read:cycles`, `read:body_measurement`) | No indicado | 100/min y 10 000/día por defecto — **V** [rate limiting](https://developer.whoop.com/docs/developing/rate-limiting) | Términos de uso (no leídos, **NV**); membresía no mencionada | Recuperación (HRV, FC reposo), sueño, entrenos, strain — **V** | Media | Medio (v1 retirada) |
| **Oura** | Sí, API v2 — **P** [docs](https://cloud.ouraring.com/docs/authentication) | OAuth2; tokens personales **deprecados** — **V** | No indicado | Límites por token y por app (429), sin cifra publicada — **V** (OpenAPI 1.35) | Gen3+ sin membresía activa **no** accede a la API — **V** [soporte](https://support.ouraring.com/hc/en-us/articles/4415266939155-The-Oura-API) | daily_activity, readiness, sleep, heartrate, spo2, stress, session… — **P** (vo2_max y workout no vistos en la parte leída) | Media | Medio (depende de membresía) |
| **Strava** | Sí, API v3 — **V** [getting started](https://developers.strava.com/docs/getting-started/) | OAuth2; crear app requiere suscripción Strava — **V** | Suscripción Strava | 200/15 min y 2000/día; nuevas apps con capacidad 1 atleta ("Single Player Mode") — **V** [rate limits](https://developers.strava.com/docs/rate-limits/) | **No guardar datos más de 7 días en caché**, borrar en 48 h, prohibido uso en IA/ML, no cobrar — **V** [API policy](https://www.strava.com/legal/api_policy) (vigente desde 2026-06-01) | Actividades, rutas, equipo | **Baja**: la regla de 7 días choca con "el histórico es el activo" | Alto |
| **Withings** | Sí, Public Health Data API — **V** [docs](https://developer.withings.com/llms.md) | OAuth2; código de autorización caduca en 30 s, access 3 h, refresh 1 año rotativo | Sin contrato para la API pública; precio no indicado | No más de 1 consulta cada 10 min por usuario | — | Peso, % grasa, masa grasa y magra, músculo, TA, FC, VO2max, sueño, actividad — **V** | Media | Medio |
| **Básculas BLE** | Estándar Bluetooth SIG **Weight Scale Service** y **Body Composition Service** — **V** [WSS 1.0.1](https://www.bluetooth.com/specifications/specs/weight-scale-service-1-0-1/), [BCS](https://www.bluetooth.com/specifications/specs/body-composition-service-bcs/) | Emparejamiento BLE | — | — | Muchas básculas usan protocolos propios (**NV**) | Peso, composición (BIA: estimación) | Baja ahora: BLE desde Tauri requiere plugin nativo y permisos; mejor exportar CSV de su app | Alto |
| **Dinamómetros** | Sin estándar común; apps propias (Jamar, Tindeq…) con exportación variable — **NV** | — | — | — | — | Fuerza de prensión (kg) | Vía CSV genérico | Alto |

Exportaciones manuales oficiales (vía preferida en esta fase):
- **V** Polar Flow: cada sesión en GPX, TCX o CSV ([soporte Polar](https://support.polar.com/export-training-sessions-flow)).
- **V** Withings: exportación completa en CSV ([soporte Withings](https://support.withings.com/hc/en-us/articles/360001391287-Privacy-How-can-I-export-my-data)).
- **V** Strava: archivo de la cuenta por correo; actividad suelta en FIT/GPX/TCX ([soporte Strava](https://support.strava.com/en-us/articles/15401919-how-do-i-export-my-strava-data)).
  **NV** contenido exacto del archivo masivo.
- **NV** Garmin Connect: exportación de actividad suelta (FIT original) y solicitud de datos
  de la cuenta; no se encontró página oficial de soporte en esta consulta.

## 3. Formatos de archivo

- **FIT**: protocolo binario de Garmin, gratuito, se permite implementarlo en software propio
  siempre que se respete el estándar — **V** [FIT Protocol License](https://thisisant.developer.garmin.com/pages/developer/ant/licensing/flexible-and-interoperable-data-transfer-fit-protocol-license/index.html).
  Cabecera de 12 o 14 bytes con ".FIT", CRC de 16 bits al final, cabeceras de registro
  normales y de marca de tiempo comprimida, arquitectura por definición, valores inválidos
  por tipo base, datos de desarrollador, archivos encadenados — **V**
  [FIT protocol](https://developer.garmin.com/fit/articles/fit-protocol/fit_protocol.html).
  Se usará el crate `fitparser` 0.12.0 (MIT, verificado en crates.io) en vez del SDK de Garmin
  (cuyo código es confidencial según la licencia). **NV**: época FIT y semicírculos no
  aparecen en ese documento; se usará lo que implementa `fitparser`.
- **XML (GPX, TCX, Apple Health)**: `quick-xml` (MIT) no expande entidades de la DTD; su
  resolvedor por defecto solo admite las 5 predefinidas — **V** (código fuente
  `quick-xml` 0.40 `de/resolver.rs`). Defensa XXE según
  [OWASP](https://cheatsheetseries.owasp.org/cheatsheets/XML_External_Entity_Prevention_Cheat_Sheet.html):
  no resolver nunca entidades externas ni internas definidas por el archivo.

## 4. Conclusión y alcance de esta fase

1. Implementar **importación de archivos** (CSV, JSON, GPX, TCX, FIT, export de Apple Health)
   sin red, que cubre Apple Watch, Garmin, Polar, Withings, Strava y dinamómetros por su
   exportación oficial.
2. Arquitectura de adapters preparada para APIs, con los adapters de API **declarados pero
   no disponibles** y sin credenciales.
3. App iOS: solo diseño de alcance (1.3). Integraciones por API: candidatas por orden
   Garmin Personal, Withings, Polar; descartadas por condiciones Strava (7 días) y, por
   ahora, Google Health (revisión Restricted). Cada una requiere decisión explícita de Tito
   (red, credenciales en el llavero de macOS) y un change propio.
