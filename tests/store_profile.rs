mod support;

use app::models::{ContactSource, Lead, LeadStatus, Role, Tenant};
use laravel::testing::prelude::*;
use serde_json::json;
use support::member_of;

#[laravel::test]
async fn the_store_shows_how_to_reach_the_business(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let store = format!("/tienda/{}", tenant.slug);

    app.get(&store)
        .await
        .assert_inertia()
        .equals("store.whatsapp_url", json!(null))
        .equals("store.has_privacy_policy", false);
    app.get(format!("{store}/privacidad")).await.assert_not_found();

    let profile = json!({
        "whatsapp_phone": "+51 987 654 321",
        "contact_email": "Ventas@Tienda.pe",
        "opening_hours": "Lun a sáb, 9:00 a 19:00",
        "privacy_policy": "Usamos tus datos solo para atender tu pedido.",
        "terms": "  ",
    });
    app.put("/panel/api/store-profile")
        .acting_as(&seller)
        .json(profile.clone())
        .await
        .assert_forbidden();
    app.put("/panel/api/store-profile")
        .acting_as(&admin)
        .json(json!({ "whatsapp_phone": "987" }))
        .await
        .assert_invalid(&["whatsapp_phone"]);
    app.put("/panel/api/store-profile")
        .acting_as(&admin)
        .json(profile)
        .await
        .assert_ok()
        .assert_json_path("contact_email", "ventas@tienda.pe")
        .assert_json_path("terms", json!(null));

    app.get(&store)
        .await
        .assert_inertia()
        .equals("store.whatsapp_url", "https://wa.me/51987654321")
        .equals("store.has_privacy_policy", true)
        .equals("store.has_terms", false);
    app.get(format!("{store}/privacidad"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("store/Legal")
        .equals("text", "Usamos tus datos solo para atender tu pedido.");
    app.get(format!("{store}/terminos")).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_visitor_asking_to_be_contacted_becomes_a_web_lead(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let url = format!("/tienda/{}/api/contacto", tenant.slug);

    app.post(&url)
        .json(json!({ "name": "Rosa", "message": "Busco una figura de Goku", "accepts_privacy": false }))
        .await
        .assert_invalid(&["phone", "accepts_privacy"]);
    // Bots fill the hidden field; nothing is saved but they get the same answer.
    app.post(&url)
        .json(json!({
            "name": "Bot", "phone": "987654321", "message": "spam",
            "accepts_privacy": true, "website": "http://spam.example",
        }))
        .await
        .assert_no_content();
    app.post(&url)
        .json(json!({
            "name": "Rosa Quispe", "phone": "987 654 321",
            "message": "Busco una figura de Goku de 30 cm", "accepts_privacy": true,
        }))
        .await
        .assert_no_content();

    let leads = Lead::query().filter(Lead::tenant_id.eq(tenant.id)).get().await?;
    assert_eq!(leads.len(), 1);
    let lead = &leads[0];
    assert_eq!(lead.contact_name, "Rosa Quispe");
    assert_eq!(lead.title, "Consulta web: Busco una figura de Goku de 30 cm");
    assert_eq!(lead.source, ContactSource::Web);
    assert_eq!(lead.status, LeadStatus::New);
    assert_eq!(lead.assigned_user_id, None);

    let closed = Tenant::factory().inactive().create().await?;
    app.post(format!("/tienda/{}/api/contacto", closed.slug))
        .json(json!({ "name": "Rosa", "phone": "987654321", "message": "Hola", "accepts_privacy": true }))
        .await
        .assert_not_found();

    Ok(())
}
