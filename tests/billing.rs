mod support;

use app::models::{DocumentSeries, Order, OrderStatus, Role, SalesDocument, Tenant, is_valid_ruc};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use support::{member_of, paid_order};

#[test]
fn ruc_check_digits_are_verified() {
    assert!(is_valid_ruc("20131312955"));
    assert!(is_valid_ruc("20600000005"));
    assert!(!is_valid_ruc("20600000006"));
    assert!(!is_valid_ruc("30600000005"));
    assert!(!is_valid_ruc("2060000000"));
}

#[laravel::test]
async fn admins_keep_the_company_tax_data(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;

    let empty = app.get("/panel/api/company-settings").acting_as(&admin).await;
    empty.assert_ok();
    assert!(empty.json().is_null());
    app.get("/panel/api/company-settings")
        .acting_as(&seller)
        .await
        .assert_forbidden();
    app.get("/panel/empresa").acting_as(&seller).await.assert_forbidden();

    let form = json!({
        "legal_name": "Weaboo Store S.A.C.",
        "trade_name": "Weaboo",
        "ruc": "20600000006",
        "fiscal_address": "Av. Arequipa 1234, Lince",
        "ubigeo": "150116",
        "tax_regime": "mype",
        "igv_rate": "18",
    });
    app.put("/panel/api/company-settings")
        .acting_as(&admin)
        .json(form.clone())
        .await
        .assert_invalid(&["ruc"]);

    let mut fixed = form.clone();
    fixed["ruc"] = json!("20600000005");
    app.put("/panel/api/company-settings")
        .acting_as(&admin)
        .json(fixed.clone())
        .await
        .assert_ok();
    fixed["trade_name"] = json!("");
    app.put("/panel/api/company-settings")
        .acting_as(&admin)
        .json(fixed)
        .await
        .assert_ok();

    app.get("/panel/api/company-settings")
        .acting_as(&admin)
        .await
        .assert_json_path("ruc", "20600000005")
        .assert_json_path("trade_name", serde_json::Value::Null)
        .assert_json_path("tax_regime", "mype");

    Ok(())
}

#[laravel::test]
async fn series_follow_the_sunat_format(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    for (document_type, series) in [
        ("invoice", "B001"),
        ("receipt", "F001"),
        ("delivery_guide", "T01"),
        ("invoice", "F-01"),
    ] {
        app.post("/panel/api/document-series")
            .acting_as(&admin)
            .json(json!({ "document_type": document_type, "series": series }))
            .await
            .assert_invalid(&["series"]);
    }

    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "invoice", "series": "f001" }))
        .await
        .assert_created()
        .assert_json_path("series", "F001")
        .assert_json_path("next_correlative", 1);
    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "invoice", "series": "F001" }))
        .await
        .assert_invalid(&["series"]);
    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "internal_dispatch_note", "series": "D1", "next_correlative": 120 }))
        .await
        .assert_created()
        .assert_json_path("next_correlative", 120);

    app.get("/panel/api/document-series")
        .acting_as(&admin)
        .await
        .assert_json_path("0.series", "F001")
        .assert_json_path("1.series", "D1");

    Ok(())
}

#[laravel::test]
async fn a_paid_order_gets_one_dispatch_note(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let mut order = paid_order(&app, &tenant).await?;
    let url = format!("/panel/api/orders/{}/documents", order.id);
    let note = json!({ "document_type": "internal_dispatch_note" });

    // Electronic documents wait for the invoicing provider.
    app.post(&url)
        .acting_as(&admin)
        .json(json!({ "document_type": "receipt" }))
        .await
        .assert_invalid(&["document_type"]);
    // No series yet.
    app.post(&url)
        .acting_as(&admin)
        .json(note.clone())
        .await
        .assert_invalid(&["document_type"]);

    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "internal_dispatch_note", "series": "D001" }))
        .await
        .assert_created();

    app.post(&url)
        .acting_as(&seller)
        .json(note.clone())
        .await
        .assert_forbidden();

    let issued = app.post(&url).acting_as(&admin).json(note.clone()).await;
    issued
        .assert_created()
        .assert_json_path("full_number", "D001-00000001")
        .assert_json_path("total", "120.00")
        .assert_json_path("creator_name", admin.name.clone());
    let document_id = issued.json()["id"].as_u64().unwrap();

    // A retry hands back the same note.
    app.post(&url)
        .acting_as(&admin)
        .json(note.clone())
        .await
        .assert_ok()
        .assert_json_path("id", document_id);
    assert_eq!(SalesDocument::query().count().await?, 1);

    app.get(format!("/panel/api/sales-documents/{document_id}"))
        .acting_as(&seller)
        .await
        .assert_ok()
        .assert_json_path("snapshot.order_number", order.order_number.clone())
        .assert_json_path("snapshot.receiver.document_number", "45678912")
        .assert_json_path("snapshot.receiver.district", "Lince")
        .assert_json_path("snapshot.lines.0.description", "Figura Goku")
        .assert_json_path("snapshot.issuer.name", tenant.name.clone());

    // Voiding keeps the number used; the next note takes the following one.
    let void_url = format!("/panel/api/sales-documents/{document_id}/void");
    app.post(&void_url)
        .acting_as(&seller)
        .json(json!({ "reason": "Error" }))
        .await
        .assert_forbidden();
    app.post(&void_url)
        .acting_as(&admin)
        .json(json!({ "reason": "  " }))
        .await
        .assert_invalid(&["reason"]);
    app.post(&void_url)
        .acting_as(&admin)
        .json(json!({ "reason": "Cambió la dirección" }))
        .await
        .assert_ok()
        .assert_json_path("void_reason", "Cambió la dirección")
        .assert_json_path("voider_name", admin.name.clone());
    app.post(&void_url)
        .acting_as(&admin)
        .json(json!({ "reason": "Otra vez" }))
        .await
        .assert_invalid(&["reason"]);

    app.post(&url)
        .acting_as(&admin)
        .json(note.clone())
        .await
        .assert_created()
        .assert_json_path("full_number", "D001-00000002");
    let listed = app.get(&url).acting_as(&seller).await;
    listed.assert_ok().assert_json_path("0.full_number", "D001-00000002");
    assert!(listed.json()[1]["voided_at"].is_string());

    // Cancelled orders don't get one.
    update!(order {
        status: OrderStatus::Cancelled
    })
    .await?;
    app.post(&url)
        .acting_as(&admin)
        .json(note)
        .await
        .assert_invalid(&["document_type"]);

    Ok(())
}

#[laravel::test]
async fn notes_take_consecutive_numbers_and_never_share_one(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "internal_dispatch_note", "series": "D001" }))
        .await
        .assert_created();

    let mut orders = Vec::new();
    for _ in 0..4 {
        orders.push(paid_order(&app, &tenant).await?);
    }
    let note = json!({ "document_type": "internal_dispatch_note" });
    let issue = |order: &Order| {
        app.post(format!("/panel/api/orders/{}/documents", order.id))
            .acting_as(&admin)
            .json(note.clone())
    };

    let (a, b, c, d) = tokio::join!(
        issue(&orders[0]),
        issue(&orders[1]),
        issue(&orders[2]),
        issue(&orders[3])
    );
    for response in [&a, &b, &c, &d] {
        response.assert_created();
    }

    let mut numbers: Vec<u32> = SalesDocument::query()
        .get()
        .await?
        .into_iter()
        .map(|document| document.correlative)
        .collect();
    numbers.sort();
    assert_eq!(numbers, [1, 2, 3, 4]);

    let series = DocumentSeries::query().first().await?.unwrap();
    assert_eq!(series.next_correlative, 5);

    // Besides the series lock, the database itself refuses a repeated number.
    let first = SalesDocument::query().first().await?.unwrap();
    let repeated = create!(SalesDocument {
        tenant_id: first.tenant_id,
        order_id: orders[0].id,
        customer_id: first.customer_id,
        document_type: first.document_type,
        series: &first.series,
        correlative: first.correlative,
        full_number: &first.full_number,
        issue_date: first.issue_date,
        currency: &first.currency,
        subtotal: first.subtotal.clone(),
        tax_total: first.tax_total.clone(),
        total: first.total.clone(),
        snapshot_json: first.snapshot_json.clone(),
    })
    .await;
    assert!(repeated.is_err());

    Ok(())
}

#[laravel::test]
async fn documents_stay_inside_their_store(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let stranger = member_of(&other, Role::Admin).await?;
    app.post("/panel/api/document-series")
        .acting_as(&admin)
        .json(json!({ "document_type": "internal_dispatch_note", "series": "D001" }))
        .await
        .assert_created();
    let order = paid_order(&app, &tenant).await?;
    let document = app
        .post(format!("/panel/api/orders/{}/documents", order.id))
        .acting_as(&admin)
        .json(json!({ "document_type": "internal_dispatch_note" }))
        .await
        .json();
    let series = DocumentSeries::query().first().await?.unwrap();

    app.get(format!("/panel/api/sales-documents/{}", document["id"]))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.get(format!("/panel/api/orders/{}/documents", order.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.patch(format!("/panel/api/document-series/{}", series.id))
        .acting_as(&stranger)
        .json(json!({ "is_active": false }))
        .await
        .assert_not_found();

    app.patch(format!("/panel/api/document-series/{}", series.id))
        .acting_as(&admin)
        .json(json!({ "is_active": false }))
        .await
        .assert_ok()
        .assert_json_path("is_active", false);

    Ok(())
}
