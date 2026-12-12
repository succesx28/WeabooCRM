mod support;

use app::models::{
    Activity, Customer, Lead, LeadStatus, Opportunity, OpportunityStage, Order, PaymentStatus, Role, Tenant, User,
};
use laravel::model::update;
use laravel::testing::prelude::*;
use support::{member_of, place_order, product_in};

async fn customer_of(tenant: &Tenant, seller: Option<&User>) -> laravel::Result<Customer> {
    let assigned_user_id = seller.map(|seller| seller.id);
    Customer::factory()
        .for_(Customer::tenant, tenant)
        .state(move |customer, _| customer.assigned_user_id(assigned_user_id))
        .create()
        .await
}

fn new_lead() -> serde_json::Value {
    json!({
        "title": "Figuras para cumpleaños",
        "contact_name": "Lucía Torres",
        "phone": "987 111 222",
        "source": "whatsapp",
        "estimated_value": "450.00",
    })
}

#[laravel::test]
async fn sellers_only_work_their_own_customers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let beto = member_of(&tenant, Role::Seller).await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let customer = customer_of(&tenant, Some(&ana)).await?;
    let url = format!("/panel/api/customers/{}", customer.id);

    app.get("/panel/api/customers")
        .acting_as(&ana)
        .await
        .assert_ok()
        .assert_json_path("total", 1);
    app.get("/panel/api/customers")
        .acting_as(&beto)
        .await
        .assert_json_path("total", 0);
    app.get(&url).acting_as(&beto).await.assert_not_found();
    app.patch(&url)
        .acting_as(&beto)
        .json(json!({ "notes": "mío" }))
        .await
        .assert_not_found();
    app.get(format!("{url}/activities"))
        .acting_as(&beto)
        .await
        .assert_not_found();
    app.get(format!("/panel/clientes/{}", customer.id))
        .acting_as(&beto)
        .await
        .assert_not_found();

    // A seller can't hand a customer to someone else, or claim one for someone else.
    app.patch(&url)
        .acting_as(&ana)
        .json(json!({ "assigned_user_id": beto.id }))
        .await
        .assert_invalid(&["assigned_user_id"]);
    app.post("/panel/api/customers")
        .acting_as(&beto)
        .json(json!({
            "document_type": "dni", "document_number": "41234567",
            "first_name": "Carlos", "last_name": "Rojas", "assigned_user_id": ana.id,
        }))
        .await
        .assert_invalid(&["assigned_user_id"]);

    // What a seller registers is theirs.
    app.post("/panel/api/customers")
        .acting_as(&beto)
        .json(json!({
            "document_type": "dni", "document_number": "41234567",
            "first_name": "Carlos", "last_name": "Rojas",
        }))
        .await
        .assert_created()
        .assert_json_path("assignee.id", beto.id);

    // An admin sees everyone and reassigns.
    app.get("/panel/api/customers")
        .acting_as(&admin)
        .await
        .assert_json_path("total", 2);
    app.patch(&url)
        .acting_as(&admin)
        .json(json!({ "assigned_user_id": beto.id }))
        .await
        .assert_ok()
        .assert_json_path("assignee.id", beto.id);
    app.get(&url).acting_as(&ana).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn customers_are_identified_by_document(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let delivery = member_of(&tenant, Role::DeliveryOperator).await?;

    let company = json!({ "document_type": "ruc", "document_number": "20123456789", "business_name": "Otaku SAC" });
    app.post("/panel/api/customers")
        .acting_as(&admin)
        .json(company.clone())
        .await
        .assert_created()
        .assert_json_path("name", "Otaku SAC");
    app.post("/panel/api/customers")
        .acting_as(&admin)
        .json(company)
        .await
        .assert_invalid_messages(&[("document_number", "Ya existe un cliente con ese documento.")]);

    app.post("/panel/api/customers")
        .acting_as(&admin)
        .json(json!({ "document_type": "dni", "document_number": "1234", "first_name": "A", "last_name": "B" }))
        .await
        .assert_invalid_messages(&[("document_number", "El DNI debe tener 8 dígitos.")]);
    app.post("/panel/api/customers")
        .acting_as(&admin)
        .json(json!({ "document_type": "ruc", "document_number": "20123456780" }))
        .await
        .assert_invalid(&["business_name"]);
    app.post("/panel/api/customers")
        .acting_as(&admin)
        .json(json!({ "document_type": "dni", "document_number": "45678911" }))
        .await
        .assert_invalid(&["first_name", "last_name"]);

    app.get("/panel/api/customers")
        .acting_as(&delivery)
        .await
        .assert_forbidden();
    app.get("/panel/clientes").acting_as(&delivery).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_customer_list_sums_what_each_customer_paid(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (_, variant) = product_in(&tenant, "Figura Goku", "129.90", 10).await?;
    place_order(&app, &tenant, &variant, 1, "129.90").await;
    place_order(&app, &tenant, &variant, 2, "259.80").await;

    let mut paid = Order::query().order_by(Order::id).first().await?.unwrap();
    update!(paid {
        payment_status: PaymentStatus::Paid
    })
    .await?;
    let customer = Customer::query().first().await?.unwrap();

    app.post(format!("/panel/api/customers/{}/activities", customer.id))
        .acting_as(&admin)
        .json(json!({ "activity_type": "call", "description": "Confirmó la dirección de entrega." }))
        .await
        .assert_created()
        .assert_json_path("author_name", admin.name.clone());
    app.post(format!("/panel/api/customers/{}/activities", customer.id))
        .acting_as(&admin)
        .json(json!({ "activity_type": "call", "description": "Mañana", "occurred_at": "2099-01-01T00:00:00Z" }))
        .await
        .assert_invalid(&["occurred_at"]);

    app.get("/panel/api/customers?search=4567")
        .acting_as(&admin)
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.name", "Rosa Quispe Mamani")
        .assert_json_path("data.0.masked_document", "45****12")
        .assert_json_path("data.0.source", "tienda_online")
        .assert_json_path("data.0.paid_orders_count", 1)
        .assert_json_path("data.0.total_purchased", "129.90");

    let detail = app
        .get(format!("/panel/api/customers/{}", customer.id))
        .acting_as(&admin)
        .await;
    detail.assert_json_path("document_number", "45678912");
    assert!(detail.json()["last_activity_at"].is_string());

    app.get(format!("/panel/api/customers/{}/orders", customer.id))
        .acting_as(&admin)
        .await
        .assert_json_path("total", 2);

    Ok(())
}

#[laravel::test]
async fn converting_a_lead_makes_one_customer_and_keeps_its_history(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let seller = member_of(&tenant, Role::Seller).await?;

    let lead = app.post("/panel/api/leads").acting_as(&seller).json(new_lead()).await;
    lead.assert_created()
        .assert_json_path("status", "new")
        .assert_json_path("assignee.id", seller.id);
    let lead_id = lead.json()["id"].as_u64().unwrap();

    app.post(format!("/panel/api/leads/{lead_id}/activities"))
        .acting_as(&seller)
        .json(json!({ "activity_type": "whatsapp", "description": "Pidió fotos de las figuras." }))
        .await
        .assert_created();

    let conversion = app
        .post(format!("/panel/api/leads/{lead_id}/conversion"))
        .acting_as(&seller)
        .json(json!({
            "document_type": "dni", "document_number": "47654321",
            "first_name": "Lucía", "last_name": "Torres",
            "create_opportunity": true,
        }))
        .await;
    conversion.assert_created().assert_json_path("existing_customer", false);
    let customer_id = conversion.json()["customer_id"].as_u64().unwrap();

    let customer = Customer::find_or_fail(customer_id).await?;
    assert_eq!(customer.phone.as_deref(), Some("987 111 222"));
    assert_eq!(customer.assigned_user_id, Some(seller.id));
    assert_eq!(customer.display_name(), "Lucía Torres");

    let lead = Lead::find_or_fail(lead_id).await?;
    assert_eq!(lead.status, LeadStatus::Converted);
    assert_eq!(lead.customer_id, Some(customer_id));

    let opportunity = Opportunity::query().first().await?.unwrap();
    assert_eq!(opportunity.customer_id, customer_id);
    assert_eq!(opportunity.estimated_amount.to_string(), "450.00");
    assert_eq!(opportunity.stage, OpportunityStage::Qualified);

    // The lead's history now shows on the customer too.
    app.get(format!("/panel/api/customers/{customer_id}/activities"))
        .acting_as(&seller)
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.description", "Pidió fotos de las figuras.");

    app.post(format!("/panel/api/leads/{lead_id}/conversion"))
        .acting_as(&seller)
        .json(json!({ "document_type": "dni", "document_number": "47654321", "first_name": "L", "last_name": "T" }))
        .await
        .assert_invalid_messages(&[("status", "ya fue convertido")]);
    assert_eq!(Customer::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn converting_with_a_known_document_links_the_existing_customer(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let beto = member_of(&tenant, Role::Seller).await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let known = customer_of(&tenant, Some(&ana)).await?;
    let conversion = |document: &str| json!({ "document_type": "dni", "document_number": document, "first_name": "Otro", "last_name": "Nombre" });

    let lead_id = app
        .post("/panel/api/leads")
        .acting_as(&beto)
        .json(new_lead())
        .await
        .json()["id"]
        .as_u64()
        .unwrap();

    // Beto can't take over Ana's customer by converting a lead with their document.
    app.post(format!("/panel/api/leads/{lead_id}/conversion"))
        .acting_as(&beto)
        .json(conversion(&known.document_number))
        .await
        .assert_invalid(&["document_number"]);

    app.patch(format!("/panel/api/leads/{lead_id}"))
        .acting_as(&admin)
        .json(json!({ "assigned_user_id": ana.id }))
        .await
        .assert_ok();
    app.post(format!("/panel/api/leads/{lead_id}/conversion"))
        .acting_as(&ana)
        .json(conversion(&known.document_number))
        .await
        .assert_created()
        .assert_json_path("existing_customer", true)
        .assert_json_path("customer_id", known.id);

    let unchanged = Customer::find_or_fail(known.id).await?;
    assert_eq!(unchanged.first_name, known.first_name);
    assert_eq!(Customer::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn leads_move_through_their_statuses(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let lead_id = app
        .post("/panel/api/leads")
        .acting_as(&seller)
        .json(new_lead())
        .await
        .json()["id"]
        .as_u64()
        .unwrap();
    let url = format!("/panel/api/leads/{lead_id}");

    app.post("/panel/api/leads")
        .acting_as(&seller)
        .json(json!({ "title": "Sin contacto", "contact_name": "Nadie" }))
        .await
        .assert_invalid(&["phone", "email"]);

    app.patch(&url)
        .acting_as(&seller)
        .json(json!({ "status": "converted" }))
        .await
        .assert_invalid(&["status"]);
    app.patch(&url)
        .acting_as(&seller)
        .json(json!({ "status": "contacted", "next_follow_up_on": "2020-01-01" }))
        .await
        .assert_ok()
        .assert_json_path("status", "contacted")
        .assert_json_path("estimated_value", "450.00");

    app.get("/panel/api/leads?follow_up_due=true")
        .acting_as(&seller)
        .await
        .assert_json_path("total", 1);
    app.get("/panel/api/dashboard/leads")
        .acting_as(&seller)
        .await
        .assert_ok()
        .assert_json_path("new_this_week", 1)
        .assert_json_path("follow_ups_due", 1)
        .assert_json_path("open", 1);

    app.patch(&url)
        .acting_as(&seller)
        .json(json!({ "status": "discarded" }))
        .await
        .assert_ok();
    app.get("/panel/api/leads?follow_up_due=true")
        .acting_as(&seller)
        .await
        .assert_json_path("total", 0);
    app.post(format!("{url}/conversion"))
        .acting_as(&seller)
        .json(json!({ "document_type": "dni", "document_number": "47654321", "first_name": "L", "last_name": "T" }))
        .await
        .assert_invalid(&["status"]);

    Ok(())
}

#[laravel::test]
async fn opportunities_close_and_reopen(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let beto = member_of(&tenant, Role::Seller).await?;
    let mine = customer_of(&tenant, Some(&ana)).await?;
    let theirs = customer_of(&tenant, Some(&beto)).await?;

    app.post("/panel/api/opportunities")
        .acting_as(&ana)
        .json(json!({ "customer_id": theirs.id, "title": "Pedido mayorista", "estimated_amount": "1200" }))
        .await
        .assert_invalid(&["customer_id"]);

    let created = app
        .post("/panel/api/opportunities")
        .acting_as(&ana)
        .json(json!({ "customer_id": mine.id, "title": "Pedido mayorista", "estimated_amount": "1200" }))
        .await;
    created
        .assert_created()
        .assert_json_path("stage", "new")
        .assert_json_path("customer.id", mine.id);
    let url = format!("/panel/api/opportunities/{}", created.json()["id"]);

    let won = app.patch(&url).acting_as(&ana).json(json!({ "stage": "won" })).await;
    won.assert_ok();
    assert!(won.json()["closed_at"].is_string());

    app.get("/panel/api/dashboard/opportunities")
        .acting_as(&ana)
        .await
        .assert_json_path("open", 0)
        .assert_json_path("won_this_month", 1)
        .assert_json_path("won_amount_this_month", "1200.00");
    app.get("/panel/api/dashboard/opportunities")
        .acting_as(&beto)
        .await
        .assert_json_path("won_this_month", 0);

    let reopened = app
        .patch(&url)
        .acting_as(&ana)
        .json(json!({ "stage": "proposal" }))
        .await;
    assert!(reopened.json()["closed_at"].is_null());

    app.patch(&url)
        .acting_as(&beto)
        .json(json!({ "stage": "lost" }))
        .await
        .assert_not_found();
    app.get("/panel/api/opportunities?stage=proposal")
        .acting_as(&ana)
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.customer.name", mine.display_name());

    Ok(())
}

#[laravel::test]
async fn crm_records_of_other_stores_are_invisible(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let outsider = member_of(&other, Role::Seller).await?;
    let customer = customer_of(&other, None).await?;
    let lead = Lead::query().count().await?;
    assert_eq!(lead, 0);

    app.get(format!("/panel/api/customers/{}", customer.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.post("/panel/api/opportunities")
        .acting_as(&admin)
        .json(json!({ "customer_id": customer.id, "title": "X", "estimated_amount": "1" }))
        .await
        .assert_invalid(&["customer_id"]);
    app.post("/panel/api/customers")
        .acting_as(&admin)
        .json(json!({
            "document_type": "dni", "document_number": "41234567",
            "first_name": "Carlos", "last_name": "Rojas", "assigned_user_id": outsider.id,
        }))
        .await
        .assert_invalid(&["assigned_user_id"]);

    let assignees = app.get("/panel/api/crm/assignees").acting_as(&admin).await;
    assert!(
        assignees
            .json()
            .as_array()
            .unwrap()
            .iter()
            .all(|member| member["id"] != outsider.id),
        "members of other stores are never offered"
    );
    assert_eq!(Activity::query().count().await?, 0);

    Ok(())
}
