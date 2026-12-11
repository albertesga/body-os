# App iOS complementaria — alcance (no se construye en esta fase)

**Estado:** documento de alcance. Sin código, sin cuenta de desarrollador, sin decisión de
construirla. Sirve para decidir con información.

## Por qué existiría
HealthKit no tiene almacén en macOS (V, fase 1). La única forma de leer Salud de forma directa
es una app iOS. Hoy el camino sin app es el export manual (`export.zip`), que es voluntario,
lento y puntual.

## Qué haría (mínimo)
- Pedir permiso de **lectura por tipo** (los de la tabla de `research.md`, uno a uno, el
  usuario elige) y leer solo en el momento de exportar.
- Generar un archivo **`body-os-import/v1`** (JSON, ya soportado por la importación) con los
  datos del rango elegido y entregarlo con la hoja de compartir (AirDrop/Archivos). El usuario
  lo importa en el Mac por el flujo normal (vista previa, duplicados, consentimiento).
- Mostrar qué se exportó antes de compartirlo.

## Qué NO haría
- Sin servidor, sin cuenta, sin red, sin telemetría, sin sincronización en segundo plano, sin
  escribir en Salud, sin guardar copia de los datos en la app.

## Privacidad y consentimiento
- Los datos de salud salen del iPhone solo cuando el usuario comparte el archivo.
- Texto de uso de Salud en el *Info.plist*, descripción clara y revocable desde Ajustes de iOS.
- El archivo no lleva credenciales; la fuente se rotula "Body OS (iPhone)".

## Requisitos y riesgos (a confirmar antes de decidir)
- Programa de desarrollador de Apple (coste anual) y revisión de la App Store o distribución
  por TestFlight/instalación propia **(NV: condiciones y precio actuales sin verificar)**.
- Mantenimiento por cada versión de iOS; permisos de HealthKit pueden cambiar.
- Requiere Swift/Xcode: pila distinta de la del resto del repo.

## Alternativas
1. Seguir con el export manual (coste cero, esta fase).
2. App iOS mínima como la descrita.
3. Atajos de iOS que generen el JSON (sin app propia): no verificado que Atajos pueda leer
   todos los tipos (NV).

## Recomendación
Probar primero el import de `export.zip` con datos reales. Decidir la app iOS solo si el
export manual resulta incómodo para el uso real.
