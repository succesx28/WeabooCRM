mod support;

use app::models::{
    CompanySettings, DocumentType, Order, ReceiptType, Role, SalesDocument, SunatStatus, Tenant, User, VoidStatus,
};
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use support::{member_of, paid_order};

const RUTA: &str = "https://demo.nubefact.com/api/v1/ruta-de-prueba";
const FAKE_RUTA: &str = "demo.nubefact.com/api/v1/ruta-de-prueba";

/// A store with tax data, Nubefact's demo credentials and a series for each electronic document.
async fn configured_store(app: &Application) -> laravel::Result<(Tenant, User)> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    app.put("/panel/api/company-settings")
        .acting_as(&admin)
        .json(json!({
            "legal_name": "Weaboo Store S.A.C.",
            "ruc": "20600000005",
            "fiscal_address": "Av. Arequipa 1234, Lince",
            "ubigeo": "150116",
            "tax_regime": "mype",
            "igv_rate": "18",
        }))
        .await
        .assert_ok();
    app.put("/panel/api/company-settings/provider")
        .acting_as(&admin)
        .json(json!({ "provider_url": RUTA, "provider_token": "token-de-prueba" }))
        .await
        .assert_ok();
    for (document_type, series) in [("receipt", "B001"), ("invoice", "F001"), ("delivery_guide", "T001")] {
        app.post("/panel/api/document-series")
            .acting_as(&admin)
            .json(json!({ "document_type": document_type, "series": series }))
            .await
            .assert_created();
    }

    Ok((tenant, admin))
}

/// Nubefact's answer for a document SUNAT accepted, echoing the number it was sent.
fn accepted(request: &Request) -> client::FakeResponse {
    let sent = request.data();
    client::response().json(json!({
        "tipo_de_comprobante": sent["tipo_de_comprobante"],
        "serie": sent["serie"],
        "numero": sent["numero"],
        "enlace": "https://demo.nubefact.com/cpe/abc123",
        "aceptada_por_sunat": true,
        "sunat_description": "La Boleta numero B001-1, ha sido aceptada",
        "sunat_note": null,
        "sunat_responsecode": "0",
        "sunat_soap_error": "",
        "pdf_zip_base64": "UEsDBA==",
        "xml_zip_base64": "",
        "cdr_zip_base64": "UEsDBA==",
        "codigo_hash": "xyz",
    }))
}

fn issue_receipt(app: &Application, admin: &User, order: &Order) -> laravel::testing::TestRequest {
    app.post(format!("/panel/api/orders/{}/documents", order.id))
        .acting_as(admin)
        .json(json!({ "document_type": "receipt" }))
}

#[laravel::test]
async fn nubefact_credentials_stay_secret_and_on_the_demo(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let provider = json!({ "provider_url": RUTA, "provider_token": "token-de-prueba" });

    app.put("/panel/api/company-settings/provider")
        .acting_as(&admin)
        .json(provider.clone())
        .await
        .assert_invalid(&["provider_url"]);

    let (tenant, admin) = configured_store(&app).await?;
    for url in [
        "http://demo.nubefact.com/api/v1/x",
        "https://api.nubefact.com/api/v1/x",
        "https://nubefact.com.example.org/api/v1/x",
    ] {
        app.put("/panel/api/company-settings/provider")
            .acting_as(&admin)
            .json(json!({ "provider_url": url }))
            .await
            .assert_invalid(&["provider_url"]);
    }

    // Leaving the token out keeps the saved one; it never comes back.
    let shown = app
        .put("/panel/api/company-settings/provider")
        .acting_as(&admin)
        .json(json!({ "provider_url": RUTA }))
        .await;
    shown
        .assert_ok()
        .assert_json_path("has_token", true)
        .assert_json_path("provider", "nubefact")
        .assert_json_path("production_enabled", false);
    assert!(!shown.text().contains("token-de-prueba"));

    let settings = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(tenant.id))
        .first()
        .await?
        .unwrap();
    let stored = settings.provider_token.unwrap();
    assert_ne!(stored, "token-de-prueba");
    assert_eq!(laravel::crypt::decrypt_string(&stored)?, "token-de-prueba");

    Ok(())
}

#[laravel::test]
async fn an_accepted_receipt_keeps_sunats_answer_and_files(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let http = client::fake().with(FAKE_RUTA, accepted);
    let (tenant, admin) = configured_store(&app).await?;
    let order = paid_order(&app, &tenant).await?;

    let issued = issue_receipt(&app, &admin, &order).await;
    issued
        .assert_created()
        .assert_json_path("full_number", "B001-00000001")
        .assert_json_path("sunat_status", "accepted")
        .assert_json_path("provider_link", "https://demo.nubefact.com/cpe/abc123")
        .assert_json_path("subtotal", "101.69")
        .assert_json_path("tax_total", "18.31")
        .assert_json_path("total", "120.00");
    let document_id = issued.json()["id"].as_u64().unwrap();

    http.assert_sent(|request| {
        let sent = request.data();
        request.has_header("authorization", "Token token=\"token-de-prueba\"")
            && sent["operacion"] == "generar_comprobante"
            && sent["tipo_de_comprobante"] == 2
            && sent["serie"] == "B001"
            && sent["numero"] == "1"
            && sent["cliente_tipo_de_documento"] == "1"
            && sent["cliente_numero_de_documento"] == "45678912"
            && sent["moneda"] == "1"
            && sent["porcentaje_de_igv"] == "18.00"
            && sent["total_gravada"] == "101.69"
            && sent["total_igv"] == "18.31"
            && sent["total"] == "120.00"
            && sent["items"][0]["tipo_de_igv"] == "1"
            && sent["items"][0]["precio_unitario"] == "120.00"
            && sent["items"][0]["subtotal"] == "101.69"
    });

    let document = SalesDocument::find_or_fail(document_id).await?;
    let pdf_path = document.pdf_path.clone().unwrap();
    disk.assert_exists(&pdf_path).await;
    assert!(document.xml_path.is_none());
    assert!(document.provider_response_json.unwrap().get("pdf_zip_base64").is_none());
    app.get(format!("/panel/api/sales-documents/{document_id}/file?kind=pdf"))
        .acting_as(&admin)
        .await
        .assert_ok();
    app.get(format!("/panel/api/sales-documents/{document_id}/file?kind=xml"))
        .acting_as(&admin)
        .await
        .assert_not_found();

    // Asking again returns the same receipt, without calling Nubefact; an invoice is refused.
    issue_receipt(&app, &admin, &order)
        .await
        .assert_ok()
        .assert_json_path("id", document_id);
    http.assert_sent_count(1);
    app.post(format!("/panel/api/orders/{}/documents", order.id))
        .acting_as(&admin)
        .json(json!({ "document_type": "invoice" }))
        .await
        .assert_invalid(&["document_type"]);

    Ok(())
}

#[laravel::test]
async fn a_failed_submission_is_retried_under_the_same_number(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        FAKE_RUTA,
        client::sequence()
            .push(client::response().json(json!({ "errors": "El campo cliente_direccion es inválido", "codigo": 20 })))
            .push(client::response().json(json!({ "errors": "El documento no existe" })))
            .push(accepted),
    );
    let (tenant, admin) = configured_store(&app).await?;
    let order = paid_order(&app, &tenant).await?;

    let issued = issue_receipt(&app, &admin, &order).await;
    issued
        .assert_created()
        .assert_json_path("sunat_status", "error")
        .assert_json_path("provider_message", "El campo cliente_direccion es inválido");
    let document_id = issued.json()["id"].as_u64().unwrap();

    app.post(format!("/panel/api/sales-documents/{document_id}/submission"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("sunat_status", "accepted")
        .assert_json_path("full_number", "B001-00000001");

    let operations: Vec<(String, String)> = http
        .sent()
        .iter()
        .map(|request| {
            let sent = request.data();
            (
                sent["operacion"].as_str().unwrap_or_default().to_string(),
                sent["numero"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect();
    assert_eq!(
        operations,
        [
            ("generar_comprobante".to_string(), "1".to_string()),
            ("consultar_comprobante".to_string(), "1".to_string()),
            ("generar_comprobante".to_string(), "1".to_string()),
        ]
    );
    assert_eq!(SalesDocument::query().count().await?, 1);

    // Nothing left to retry.
    app.post(format!("/panel/api/sales-documents/{document_id}/submission"))
        .acting_as(&admin)
        .await
        .assert_invalid(&["document"]);

    Ok(())
}

#[laravel::test]
async fn an_unanswered_submission_is_checked_later(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        FAKE_RUTA,
        client::sequence().push(client::failed_connection()).push(accepted),
    );
    let (tenant, admin) = configured_store(&app).await?;
    let order = paid_order(&app, &tenant).await?;

    issue_receipt(&app, &admin, &order)
        .await
        .assert_created()
        .assert_json_path("sunat_status", "pending_submission");

    // Too recent to check yet.
    assert_eq!(app::billing::refresh_pending().await?, 0);
    app.travel(3.minutes());
    assert_eq!(app::billing::refresh_pending().await?, 1);

    let document = SalesDocument::query().first().await?.unwrap();
    assert_eq!(document.sunat_status, Some(SunatStatus::Accepted));
    http.assert_sent(|request| request.data()["operacion"] == "consultar_comprobante");

    Ok(())
}

#[laravel::test]
async fn a_rejected_receipt_frees_the_order_for_a_new_one(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        FAKE_RUTA,
        client::sequence()
            .push(client::response().json(json!({
                "aceptada_por_sunat": false,
                "sunat_description": "El número de documento del receptor no es válido",
                "sunat_responsecode": "2017",
                "enlace": "https://demo.nubefact.com/cpe/rechazada",
            })))
            .push(accepted),
    );
    let (tenant, admin) = configured_store(&app).await?;
    let order = paid_order(&app, &tenant).await?;

    issue_receipt(&app, &admin, &order)
        .await
        .assert_created()
        .assert_json_path("sunat_status", "rejected")
        .assert_json_path("provider_message", "El número de documento del receptor no es válido");
    issue_receipt(&app, &admin, &order)
        .await
        .assert_created()
        .assert_json_path("full_number", "B001-00000002")
        .assert_json_path("sunat_status", "accepted");

    Ok(())
}

#[laravel::test]
async fn invoices_need_an_order_billed_to_a_ruc(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(FAKE_RUTA, accepted);
    let (tenant, admin) = configured_store(&app).await?;
    let mut order = paid_order(&app, &tenant).await?;
    let invoice = json!({ "document_type": "invoice" });
    let url = format!("/panel/api/orders/{}/documents", order.id);

    app.post(&url)
        .acting_as(&admin)
        .json(invoice.clone())
        .await
        .assert_invalid(&["document_type"]);

    update!(order {
        receipt_type: ReceiptType::Factura,
        billing_document_type: DocumentType::Ruc,
        billing_document_number: "20131312955".to_string(),
        billing_name: "Cliente Empresa S.A.C.".to_string(),
    })
    .await?;
    issue_receipt(&app, &admin, &order)
        .await
        .assert_invalid(&["document_type"]);
    app.post(&url)
        .acting_as(&admin)
        .json(invoice)
        .await
        .assert_created()
        .assert_json_path("full_number", "F001-00000001");

    http.assert_sent(|request| {
        let sent = request.data();
        sent["tipo_de_comprobante"] == 1
            && sent["cliente_tipo_de_documento"] == "6"
            && sent["cliente_numero_de_documento"] == "20131312955"
            && sent["cliente_denominacion"] == "Cliente Empresa S.A.C."
    });

    Ok(())
}

#[laravel::test]
async fn remission_guides_carry_the_transport_details(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(FAKE_RUTA, accepted);
    let (tenant, admin) = configured_store(&app).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let order = paid_order(&app, &tenant).await?;
    let url = format!("/panel/api/orders/{}/delivery-guides", order.id);
    let tomorrow = support::first_delivery_date();
    let guide = json!({
        "transfer_start_date": tomorrow,
        "gross_weight_kg": "1.5",
        "packages": 1,
        "transport_mode": "private",
        "vehicle_plate": "abc-123",
        "driver_dni": "41920371",
        "driver_first_name": "Jorge",
        "driver_last_name": "López",
        "driver_license": "q41920371",
        "arrival_ubigeo": "150122",
    });

    app.post(&url)
        .acting_as(&seller)
        .json(guide.clone())
        .await
        .assert_forbidden();

    let mut without_driver = guide.clone();
    without_driver.as_object_mut().unwrap().remove("driver_dni");
    app.post(&url)
        .acting_as(&admin)
        .json(without_driver)
        .await
        .assert_invalid(&["driver_dni"]);
    let mut public = guide.clone();
    public["transport_mode"] = json!("public");
    app.post(&url)
        .acting_as(&admin)
        .json(public)
        .await
        .assert_invalid(&["carrier_ruc", "carrier_name"]);

    app.post(&url)
        .acting_as(&admin)
        .json(guide)
        .await
        .assert_created()
        .assert_json_path("document_type", "delivery_guide")
        .assert_json_path("full_number", "T001-00000001")
        .assert_json_path("sunat_status", "accepted");

    http.assert_sent(|request| {
        let sent = request.data();
        sent["operacion"] == "generar_guia"
            && sent["tipo_de_comprobante"] == 7
            && sent["serie"] == "T001"
            && sent["motivo_de_traslado"] == "01"
            && sent["tipo_de_transporte"] == "02"
            && sent["peso_bruto_total"] == "1.50"
            && sent["peso_bruto_unidad_de_medida"] == "KGM"
            && sent["transportista_placa_numero"] == "ABC123"
            && sent["conductor_documento_numero"] == "41920371"
            && sent["conductor_numero_licencia"] == "Q41920371"
            && sent["punto_de_partida_ubigeo"] == "150116"
            && sent["punto_de_llegada_ubigeo"] == "150122"
            && sent["punto_de_llegada_direccion"] == "Av. Arequipa 1234, dpto 502, Lince"
            && sent["items"][0]["descripcion"] == "Figura Goku"
            && sent["items"][0]["cantidad"] == "1"
            && sent.get("transportista_documento_numero").is_none()
    });

    Ok(())
}

/// Nubefact's answers by operation: documents are accepted, low notices wait for SUNAT until they
/// are asked about.
fn by_operation(request: &Request) -> client::FakeResponse {
    match request.data()["operacion"].as_str() {
        Some("generar_anulacion") => client::response().json(json!({
            "aceptada_por_sunat": false,
            "sunat_description": null,
            "enlace": "https://demo.nubefact.com/anulacion/1",
        })),
        Some("consultar_anulacion") => client::response().json(json!({
            "aceptada_por_sunat": true,
            "sunat_description": "La Comunicación de baja ha sido aceptada",
            "sunat_responsecode": "0",
        })),
        _ => accepted(request),
    }
}

#[laravel::test]
async fn an_accepted_receipt_is_voided_through_a_low_notice(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(FAKE_RUTA, by_operation);
    let (tenant, admin) = configured_store(&app).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let order = paid_order(&app, &tenant).await?;
    let receipt = issue_receipt(&app, &admin, &order).await.json();
    let receipt_id = receipt["id"].as_u64().unwrap();
    let void_url = format!("/panel/api/sales-documents/{receipt_id}/void");

    app.post(&void_url)
        .acting_as(&seller)
        .json(json!({ "reason": "Error en el monto" }))
        .await
        .assert_forbidden();
    app.post(&void_url)
        .acting_as(&admin)
        .json(json!({ "reason": "Error en el monto" }))
        .await
        .assert_ok()
        .assert_json_path("void_status", "pending")
        .assert_json_path("sunat_status", "accepted")
        .assert_json_path("voided_at", serde_json::Value::Null);
    http.assert_sent(|request| {
        let sent = request.data();
        sent["operacion"] == "generar_anulacion"
            && sent["tipo_de_comprobante"] == "2"
            && sent["serie"] == "B001"
            && sent["numero"] == "1"
            && sent["motivo"] == "Error en el monto"
    });

    // Until SUNAT accepts the notice the receipt still holds the sale, and can't be noticed twice.
    issue_receipt(&app, &admin, &order)
        .await
        .assert_ok()
        .assert_json_path("id", receipt_id);
    app.post(&void_url)
        .acting_as(&admin)
        .json(json!({ "reason": "Otra vez" }))
        .await
        .assert_invalid(&["reason"]);

    app.travel(3.minutes());
    assert_eq!(app::billing::refresh_pending().await?, 1);
    let voided = SalesDocument::find_or_fail(receipt_id).await?;
    assert_eq!(voided.void_status, Some(VoidStatus::Accepted));
    assert_eq!(voided.sunat_status, Some(SunatStatus::Voided));
    assert_eq!(voided.voided_by, Some(admin.id));
    assert!(voided.is_voided());

    issue_receipt(&app, &admin, &order)
        .await
        .assert_created()
        .assert_json_path("full_number", "B001-00000002");

    Ok(())
}

#[laravel::test]
async fn a_credit_note_undoes_an_accepted_receipt(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(FAKE_RUTA, by_operation);
    let (tenant, admin) = configured_store(&app).await?;
    let order = paid_order(&app, &tenant).await?;
    let receipt_id = issue_receipt(&app, &admin, &order).await.json()["id"].as_u64().unwrap();
    let notes_url = format!("/panel/api/sales-documents/{receipt_id}/credit-notes");
    let full_return = json!({ "reason": "full_return", "description": "El cliente devolvió la figura" });

    // Credit notes for receipts number from a series starting with B.
    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "credit_note", "series": "FC01" }))
        .await
        .assert_created();
    app.post(&notes_url)
        .acting_as(&admin)
        .json(full_return.clone())
        .await
        .assert_invalid(&["document_type"]);
    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "credit_note", "series": "BC01" }))
        .await
        .assert_created();

    app.post(&notes_url)
        .acting_as(&admin)
        .json(json!({ "reason": "ruc_error", "description": "RUC equivocado" }))
        .await
        .assert_invalid(&["reason"]);

    let note = app.post(&notes_url).acting_as(&admin).json(full_return.clone()).await;
    note.assert_created()
        .assert_json_path("document_type", "credit_note")
        .assert_json_path("full_number", "BC01-00000001")
        .assert_json_path("sunat_status", "accepted")
        .assert_json_path("related_document_id", receipt_id)
        .assert_json_path("total", "120.00");
    http.assert_sent(|request| {
        let sent = request.data();
        sent["operacion"] == "generar_comprobante"
            && sent["tipo_de_comprobante"] == 3
            && sent["serie"] == "BC01"
            && sent["documento_que_se_modifica_tipo"] == 2
            && sent["documento_que_se_modifica_serie"] == "B001"
            && sent["documento_que_se_modifica_numero"] == 1
            && sent["tipo_de_nota_de_credito"] == 6
            && sent["total"] == "120.00"
    });

    // One credit note per document, and a credited receipt is no longer given a low notice.
    app.post(&notes_url)
        .acting_as(&admin)
        .json(full_return)
        .await
        .assert_invalid(&["reason"]);
    app.post(format!("/panel/api/sales-documents/{receipt_id}/void"))
        .acting_as(&admin)
        .json(json!({ "reason": "Error" }))
        .await
        .assert_invalid(&["reason"]);

    // The sale is free for a new receipt.
    issue_receipt(&app, &admin, &order)
        .await
        .assert_created()
        .assert_json_path("full_number", "B001-00000002");

    Ok(())
}

#[laravel::test]
async fn only_accepted_documents_are_corrected(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(FAKE_RUTA, client::failed_connection());
    let (tenant, admin) = configured_store(&app).await?;
    let order = paid_order(&app, &tenant).await?;
    let receipt = issue_receipt(&app, &admin, &order).await;
    receipt
        .assert_created()
        .assert_json_path("sunat_status", "pending_submission");
    let receipt_id = receipt.json()["id"].as_u64().unwrap();

    app.post(format!("/panel/api/sales-documents/{receipt_id}/void"))
        .acting_as(&admin)
        .json(json!({ "reason": "Error" }))
        .await
        .assert_invalid(&["reason"]);
    app.post(format!("/panel/api/sales-documents/{receipt_id}/credit-notes"))
        .acting_as(&admin)
        .json(json!({ "reason": "operation_cancelled", "description": "Anulación" }))
        .await
        .assert_invalid(&["reason"]);

    Ok(())
}
