//! Nubefact's JSON API, as its official PHP sample and example files show it: every operation is
//! a POST of a JSON document to the store's RUTA with `Authorization: Token token="…"`. An answer
//! carrying `errors` failed; any other answer describes the document.

use laravel::http::client;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use crate::models::{DocumentSnapshot, GuideDetails, SalesDocument, SalesDocumentType, TransportMode};

pub struct Credentials {
    pub url: String,
    pub token: String,
}

/// What came back from Nubefact.
pub enum Reply {
    Answered(Value),
    /// Nothing arrived in time: the document may or may not exist on Nubefact's side.
    NoAnswer,
}

pub async fn send(credentials: &Credentials, payload: &Value) -> laravel::Result<Reply> {
    let request = client::post(&credentials.url)
        .header("Authorization", format!("Token token=\"{}\"", credentials.token))
        .accept_json()
        .timeout(40.seconds())
        .json(payload.clone());

    let response = match request.await {
        Ok(response) => response,
        Err(client::Error::Connection(_)) => return Ok(Reply::NoAnswer),
        Err(error) => return Err(error.into()),
    };

    Ok(match response.json::<Value>() {
        Ok(body) if body.is_object() => Reply::Answered(body),
        _ => Reply::Answered(json!({
            "errors": format!("Nubefact respondió {} sin un JSON válido.", response.status().as_u16()),
        })),
    })
}

/// Nubefact's code for the document type.
fn document_code(document_type: SalesDocumentType) -> u8 {
    match document_type {
        SalesDocumentType::Invoice => 1,
        SalesDocumentType::Receipt => 2,
        SalesDocumentType::CreditNote => 3,
        SalesDocumentType::DeliveryGuide => 7,
        SalesDocumentType::InternalDispatchNote => unreachable!("internal notes never leave the store"),
    }
}

/// SUNAT's identity document codes (catalog 06), as Nubefact expects them.
fn identity_code(document_type: &str) -> &'static str {
    match document_type {
        "ruc" => "6",
        "ce" => "4",
        "passport" => "7",
        _ => "1",
    }
}

fn date(date: Date) -> String {
    date.strftime("%d-%m-%Y").to_string()
}

fn money(amount: &Decimal) -> String {
    amount.round(2).with_scale(2).to_string()
}

/// Splits a price that includes IGV into its taxable value and its IGV.
pub fn split_igv(total: &Decimal, rate: &Decimal) -> (Decimal, Decimal) {
    let factor = Decimal::from(1) + rate.clone() / Decimal::from(100);
    let value = (total.clone() / factor).round(2);
    let igv = total.clone() - value.clone();

    (value, igv)
}

/// The request that creates the document on Nubefact. Uses only what the document stored when it
/// was issued, so a resend asks for exactly the same document.
pub fn generate_payload(document: &SalesDocument) -> Value {
    let snapshot = &document.snapshot_json.0;

    if document.document_type == SalesDocumentType::DeliveryGuide {
        return guide_payload(document, snapshot);
    }

    let rate = snapshot.igv_rate.clone().unwrap_or_else(|| Decimal::from(18));
    let mut total_value = Decimal::from(0);
    let mut total_igv = Decimal::from(0);
    let mut total = Decimal::from(0);

    let items: Vec<Value> = snapshot
        .lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let (value, igv) = split_igv(&line.line_total, &rate);
            let quantity = Decimal::from(line.quantity);
            total_value += value.clone();
            total_igv += igv.clone();
            total += line.line_total.clone();

            json!({
                "unidad_de_medida": line.unit,
                "codigo": line.sku.clone().unwrap_or_else(|| format!("{:03}", index + 1)),
                "descripcion": line.description,
                "cantidad": line.quantity.to_string(),
                "valor_unitario": (value.clone() / quantity.clone()).round(10).normalized().to_string(),
                "precio_unitario": money(&(line.line_total.clone() / quantity)),
                "subtotal": money(&value),
                "tipo_de_igv": "1",
                "igv": money(&igv),
                "total": money(&line.line_total),
                "anticipo_regularizacion": "false",
            })
        })
        .collect();

    let mut payload = json!({
        "operacion": "generar_comprobante",
        "tipo_de_comprobante": document_code(document.document_type),
        "serie": document.series,
        "numero": document.correlative.to_string(),
        "sunat_transaction": 1,
        "cliente_tipo_de_documento": identity_code(&snapshot.receiver.document_type),
        "cliente_numero_de_documento": snapshot.receiver.document_number,
        "cliente_denominacion": snapshot.receiver.name,
        "cliente_direccion": receiver_address(snapshot),
        "cliente_email": "",
        "fecha_de_emision": date(document.issue_date),
        "moneda": "1",
        "porcentaje_de_igv": money(&rate),
        "total_gravada": money(&total_value),
        "total_igv": money(&total_igv),
        "total": money(&total),
        "detraccion": "false",
        "observaciones": format!("Pedido {}", snapshot.order_number),
        "enviar_automaticamente_a_la_sunat": "true",
        "enviar_automaticamente_al_cliente": "false",
        "items": items,
    });

    if let Some(credited) = &snapshot.credits {
        payload["observaciones"] = json!(credited.description);
        payload["documento_que_se_modifica_tipo"] = json!(document_code(credited.document_type));
        payload["documento_que_se_modifica_serie"] = json!(credited.series);
        payload["documento_que_se_modifica_numero"] = json!(credited.correlative);
        payload["tipo_de_nota_de_credito"] = json!(credited.reason.sunat_code());
    }

    payload
}

fn receiver_address(snapshot: &DocumentSnapshot) -> String {
    match (&snapshot.receiver.address, &snapshot.receiver.district) {
        (Some(address), Some(district)) => format!("{address}, {district}"),
        (Some(address), None) => address.clone(),
        _ => String::new(),
    }
}

fn guide_payload(document: &SalesDocument, snapshot: &DocumentSnapshot) -> Value {
    let guide: &GuideDetails = snapshot
        .guide
        .as_ref()
        .expect("a remission guide keeps its transport details");

    let mut payload = json!({
        "operacion": "generar_guia",
        "tipo_de_comprobante": document_code(document.document_type),
        "serie": document.series,
        "numero": document.correlative.to_string(),
        "cliente_tipo_de_documento": identity_code(&snapshot.receiver.document_type),
        "cliente_numero_de_documento": snapshot.receiver.document_number,
        "cliente_denominacion": snapshot.receiver.name,
        "cliente_direccion": guide.arrival_address,
        "cliente_email": "",
        "fecha_de_emision": date(document.issue_date),
        "observaciones": format!("Pedido {}", snapshot.order_number),
        // 01: venta.
        "motivo_de_traslado": "01",
        "peso_bruto_total": money(&guide.gross_weight_kg),
        "peso_bruto_unidad_de_medida": "KGM",
        "numero_de_bultos": guide.packages.to_string(),
        "tipo_de_transporte": match guide.transport_mode {
            TransportMode::Public => "01",
            TransportMode::Private => "02",
        },
        "fecha_de_inicio_de_traslado": date(guide.transfer_start_date),
        "transportista_placa_numero": guide.vehicle_plate,
        "punto_de_partida_ubigeo": guide.departure_ubigeo,
        "punto_de_partida_direccion": guide.departure_address,
        "punto_de_llegada_ubigeo": guide.arrival_ubigeo,
        "punto_de_llegada_direccion": guide.arrival_address,
        "enviar_automaticamente_al_cliente": "false",
        "items": snapshot
            .lines
            .iter()
            .filter(|line| line.unit == "NIU")
            .enumerate()
            .map(|(index, line)| json!({
                "unidad_de_medida": "NIU",
                "codigo": line.sku.clone().unwrap_or_else(|| format!("{:03}", index + 1)),
                "descripcion": line.description,
                "cantidad": line.quantity.to_string(),
            }))
            .collect::<Vec<_>>(),
    });

    if let Some(carrier) = &guide.carrier {
        payload["transportista_documento_tipo"] = json!("6");
        payload["transportista_documento_numero"] = json!(carrier.ruc);
        payload["transportista_denominacion"] = json!(carrier.name);
    }
    if let Some(driver) = &guide.driver {
        payload["conductor_documento_tipo"] = json!("1");
        payload["conductor_documento_numero"] = json!(driver.dni);
        payload["conductor_nombre"] = json!(driver.first_name);
        payload["conductor_apellidos"] = json!(driver.last_name);
        payload["conductor_numero_licencia"] = json!(driver.license);
    }

    payload
}

/// The request that asks Nubefact how the document stands.
pub fn query_payload(document: &SalesDocument) -> Value {
    let operation = match document.document_type {
        SalesDocumentType::DeliveryGuide => "consultar_guia",
        _ => "consultar_comprobante",
    };

    json!({
        "operacion": operation,
        "tipo_de_comprobante": document_code(document.document_type),
        "serie": document.series,
        "numero": document.correlative.to_string(),
    })
}

/// The request that asks SUNAT, through Nubefact, to void an accepted invoice or receipt
/// (comunicación de baja).
pub fn void_payload(document: &SalesDocument, reason: &str) -> Value {
    json!({
        "operacion": "generar_anulacion",
        "tipo_de_comprobante": document_code(document.document_type).to_string(),
        "serie": document.series,
        "numero": document.correlative.to_string(),
        "motivo": reason,
        "codigo_unico": "",
    })
}

/// The request that asks how a low notice stands.
pub fn void_query_payload(document: &SalesDocument) -> Value {
    json!({
        "operacion": "consultar_anulacion",
        "tipo_de_comprobante": document_code(document.document_type).to_string(),
        "serie": document.series,
        "numero": document.correlative.to_string(),
    })
}
