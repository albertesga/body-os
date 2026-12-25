//! Descriptors of every integration, honest about what works today. Only file import is
//! available here; API connections are listed as not available with the reason, and never
//! synchronize. The calendar of the Mac, the only one that does, is added by the app.

use std::collections::BTreeMap;

use body_os_import::adapters;
use body_os_storage::Db;
use serde::Serialize;
use ts_rs::TS;

use crate::ServiceError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationStatus {
    Available,
    NotAvailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationMethod {
    File,
    Api,
    CompanionApp,
    /// What the system already has, with its permission.
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    Off,
    On,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct IntegrationInfo {
    pub id: String,
    pub name: String,
    pub source: String,
    pub data_types: Vec<String>,
    pub status: IntegrationStatus,
    pub status_reason: Option<String>,
    pub method: IntegrationMethod,
    pub last_import: Option<String>,
    pub last_error: Option<String>,
    pub sync: SyncState,
    pub permissions: Vec<String>,
    pub config: Vec<String>,
}

fn planned(
    id: &str,
    name: &str,
    source: &str,
    method: IntegrationMethod,
    reason: &str,
    types: &[&str],
) -> IntegrationInfo {
    IntegrationInfo {
        id: id.into(),
        name: name.into(),
        source: source.into(),
        data_types: types.iter().map(|s| s.to_string()).collect(),
        status: IntegrationStatus::NotAvailable,
        status_reason: Some(reason.into()),
        method,
        last_import: None,
        last_error: None,
        sync: SyncState::Off,
        permissions: vec!["Ninguno concedido".into()],
        config: vec![],
    }
}

pub fn list_integrations(
    db: &Db,
    errors: &BTreeMap<String, String>,
) -> Result<Vec<IntegrationInfo>, ServiceError> {
    let batches = db.list_import_batches()?;
    let mut out = Vec::new();
    for a in adapters() {
        let last = batches
            .iter()
            .filter(|b| b.adapter_id == a.id())
            .map(|b| b.imported_at.clone())
            .max();
        let (source, types): (&str, &[&str]) = match a.id() {
            "csv" => (
                "Cualquier app o báscula que exporte CSV",
                &[
                    "Peso",
                    "FC en reposo",
                    "VO2max",
                    "HRV",
                    "Pasos",
                    "Distancia",
                    "Energía activa",
                    "Tiempo de ejercicio",
                ],
            ),
            "json" => (
                "Archivo body-os-import/v1 o JSON genérico",
                &["Medidas", "Actividades"],
            ),
            "gpx" => (
                "Garmin, Polar, Strava y otros (exportación de actividad)",
                &["Actividades"],
            ),
            "tcx" => (
                "Garmin, Polar, Strava y otros (exportación de actividad)",
                &["Actividades"],
            ),
            "apple_health_export" => (
                "App Salud del iPhone: Exportar todos los datos de salud (export.zip)",
                &[
                    "FC",
                    "FC en reposo",
                    "VO2max",
                    "HRV (SDNN)",
                    "Pasos",
                    "Distancia",
                    "Entrenos",
                    "Energía activa",
                    "Tiempo de ejercicio",
                    "Sueño",
                ],
            ),
            _ => (
                "Garmin y otros relojes (archivo original de la actividad)",
                &["Actividades"],
            ),
        };
        out.push(IntegrationInfo {
            id: a.id().into(),
            name: format!("Archivo {}", a.label()),
            source: source.into(),
            data_types: types.iter().map(|s| s.to_string()).collect(),
            status: IntegrationStatus::Available,
            status_reason: None,
            method: IntegrationMethod::File,
            last_import: last,
            last_error: errors.get(a.id()).cloned(),
            sync: SyncState::Off,
            permissions: vec![
                "Lee solo el archivo que eliges cada vez".into(),
                "Sin red".into(),
            ],
            config: if a.id() == "apple_health_export" {
                vec![
                    "En el iPhone: Salud, tu foto, «Exportar todos los datos de salud».".into(),
                    "Comparte el .zip con este Mac (AirDrop o Archivos).".into(),
                    "El archivo puede pesar cientos de MB: se lee sin descomprimirlo en disco."
                        .into(),
                    "Eliges el archivo y confirmas qué importar; el sueño se marca aparte.".into(),
                ]
            } else {
                vec!["Sin configuración: eliges el archivo y confirmas qué importar".into()]
            },
        });
    }
    out.push(planned("healthkit_direct", "Apple Health y Apple Watch (conexión directa)", "HealthKit", IntegrationMethod::CompanionApp, "HealthKit no tiene almacén en macOS: Apple documenta que un Mac no puede leer ni escribir sus datos. Solo sería posible con una app iOS propia.", &[]));
    out.push(planned(
        "garmin_api",
        "Garmin Connect",
        "Garmin Connect Developer Program",
        IntegrationMethod::Api,
        "Requiere red y credenciales; sin decisión de producto todavía.",
        &[],
    ));
    out.push(planned(
        "polar_api",
        "Polar AccessLink",
        "Polar Flow",
        IntegrationMethod::Api,
        "Requiere red y credenciales (OAuth2); sin decisión de producto todavía.",
        &[],
    ));
    out.push(planned(
        "withings_api",
        "Withings",
        "Withings Public API",
        IntegrationMethod::Api,
        "Requiere red y credenciales (OAuth2); sin decisión de producto todavía.",
        &[],
    ));
    out.push(planned(
        "whoop_api",
        "Whoop",
        "Whoop API",
        IntegrationMethod::Api,
        "Requiere red y credenciales (OAuth2); sin decisión de producto todavía.",
        &[],
    ));
    out.push(planned(
        "oura_api",
        "Oura",
        "Oura API v2",
        IntegrationMethod::Api,
        "Requiere red, credenciales y membresía activa de Oura.",
        &[],
    ));
    out.push(planned(
        "strava_api",
        "Strava",
        "Strava API",
        IntegrationMethod::Api,
        "Sus condiciones limitan la caché a 7 días, incompatible con conservar el histórico.",
        &[],
    ));
    out.push(planned("google_health_api", "Fitbit / Google Health", "Google Health API", IntegrationMethod::Api, "La API de Fitbit se apagó el 2 de noviembre de 2026 y la nueva exige revisión de seguridad.", &[]));
    Ok(out)
}
