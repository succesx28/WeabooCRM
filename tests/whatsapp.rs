mod support;

use app::models::{
    AuditLog, Conversation, ConversationStatus, Customer, MediaStatus, MessageStatus, Role, Tenant, User,
    WebhookProcessing, WhatsappAccount, WhatsappMessage, WhatsappWebhookEvent,
};
use app::whatsapp::download_pending_media;
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use sha2::Sha256;
use support::member_of;

const APP_SECRET: &str = "secreto-de-la-app";
const VERIFY_TOKEN: &str = "verificar-weaboo";
const PHONE_NUMBER_ID: &str = "106540352242922";
const ACCESS_TOKEN: &str = "EAA-token-de-prueba";
const CONTACT: &str = "51987654321";
const GRAPH_MESSAGES: &str = "graph.facebook.com/v27.0/106540352242922/messages";

fn app_with_meta() -> Application {
    app::testing::configure()
        .with_envs([
            ("WHATSAPP_APP_SECRET", APP_SECRET),
            ("WHATSAPP_VERIFY_TOKEN", VERIFY_TOKEN),
        ])
        .create()
}

/// A store with its WhatsApp number connected.
async fn connected_store(app: &Application) -> laravel::Result<(Tenant, User)> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    app.put("/panel/api/whatsapp-account")
        .acting_as(&admin)
        .json(json!({ "phone_number_id": PHONE_NUMBER_ID, "access_token": ACCESS_TOKEN }))
        .await
        .assert_ok();

    Ok((tenant, admin))
}

fn signature(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

fn notify(app: &Application, payload: &serde_json::Value) -> laravel::testing::TestRequest {
    let body = serde_json::to_vec(payload).unwrap();
    app.post("/api/whatsapp/webhook")
        .header("content-type", "application/json")
        .header("x-hub-signature-256", signature(APP_SECRET, &body))
        .body(body)
}

/// Meta's envelope around one change to the store's number.
fn envelope(value: serde_json::Value) -> serde_json::Value {
    let mut value = value;
    value["messaging_product"] = json!("whatsapp");
    value["metadata"] = json!({ "display_phone_number": "51999888777", "phone_number_id": PHONE_NUMBER_ID });

    json!({
        "object": "whatsapp_business_account",
        "entry": [{ "id": "102290129340398", "changes": [{ "value": value, "field": "messages" }] }],
    })
}

fn incoming_text(id: &str, body: &str) -> serde_json::Value {
    envelope(json!({
        "contacts": [{ "profile": { "name": "Rosa Quispe" }, "wa_id": CONTACT }],
        "messages": [{
            "from": CONTACT,
            "id": id,
            "timestamp": laravel::now().timestamp().as_second().to_string(),
            "type": "text",
            "text": { "body": body },
        }],
    }))
}

fn status(id: &str, status: &str) -> serde_json::Value {
    envelope(json!({
        "statuses": [{
            "id": id,
            "status": status,
            "timestamp": laravel::now().timestamp().as_second().to_string(),
            "recipient_id": CONTACT,
        }],
    }))
}

/// Meta accepting a message it was sent.
fn accepted(request: &Request) -> client::FakeResponse {
    client::response().json(json!({
        "messaging_product": "whatsapp",
        "contacts": [{ "input": request.data()["to"], "wa_id": CONTACT }],
        "messages": [{ "id": "wamid.saliente-1" }],
    }))
}

async fn only_conversation() -> laravel::Result<Conversation> {
    let mut conversations = Conversation::query().get().await?;
    assert_eq!(conversations.len(), 1);
    Ok(conversations.remove(0))
}

#[laravel::test(app = app_with_meta)]
async fn meta_verifies_the_webhook_with_the_verify_token(app: Application) -> laravel::Result<()> {
    let response = app
        .get(format!(
            "/api/whatsapp/webhook?hub.mode=subscribe&hub.challenge=1158201444&hub.verify_token={VERIFY_TOKEN}"
        ))
        .await;
    response.assert_ok();
    assert_eq!(response.text(), "1158201444");

    app.get("/api/whatsapp/webhook?hub.mode=subscribe&hub.challenge=1158201444&hub.verify_token=otro")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn without_meta_configured_nothing_is_verified(app: Application) -> laravel::Result<()> {
    app.get("/api/whatsapp/webhook?hub.mode=subscribe&hub.challenge=1&hub.verify_token=")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn forged_notifications_are_refused(app: Application) -> laravel::Result<()> {
    connected_store(&app).await?;
    let body = serde_json::to_vec(&incoming_text("wamid.1", "Hola")).unwrap();

    app.post("/api/whatsapp/webhook")
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_unauthorized();
    app.post("/api/whatsapp/webhook")
        .header("content-type", "application/json")
        .header("x-hub-signature-256", signature("otro-secreto", &body))
        .body(body)
        .await
        .assert_unauthorized();

    assert_eq!(WhatsappWebhookEvent::query().count().await?, 0);
    assert_eq!(Conversation::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn an_incoming_message_opens_one_conversation_with_its_customer(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = connected_store(&app).await?;
    let customer = Customer::factory()
        .for_(Customer::tenant, &tenant)
        .state(|customer, _| customer.phone(Some("987 654 321".to_string())))
        .create()
        .await?;

    let first = incoming_text("wamid.entrante-1", "¿Tienen la figura en stock?");
    notify(&app, &first).await.assert_ok();
    // Meta retries: the same notification changes nothing.
    notify(&app, &first).await.assert_ok();
    notify(&app, &incoming_text("wamid.entrante-2", "Es para regalo"))
        .await
        .assert_ok();

    let conversation = only_conversation().await?;
    assert_eq!(conversation.tenant_id, tenant.id);
    assert_eq!(conversation.contact_wa_id, CONTACT);
    assert_eq!(conversation.contact_name.as_deref(), Some("Rosa Quispe"));
    assert_eq!(conversation.customer_id, Some(customer.id));
    assert_eq!(conversation.status, ConversationStatus::Open);
    assert_eq!(conversation.unread_count, 2);
    assert_eq!(conversation.last_message_preview.as_deref(), Some("Es para regalo"));
    assert_eq!(WhatsappMessage::query().count().await?, 2);
    assert_eq!(WhatsappWebhookEvent::query().count().await?, 2);
    assert!(
        WhatsappWebhookEvent::query()
            .get()
            .await?
            .iter()
            .all(|event| event.processing_status == WebhookProcessing::Processed)
    );

    let url = format!("/panel/api/conversations/{}", conversation.id);
    app.get(format!("{url}/messages"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("data.0.body", "¿Tienen la figura en stock?")
        .assert_json_path("data.1.direction", "inbound")
        .assert_json_path("has_more", false);
    app.get("/panel/api/conversations/unread")
        .acting_as(&admin)
        .await
        .assert_json_path("conversations", 1);
    app.post(format!("{url}/read"))
        .acting_as(&admin)
        .await
        .assert_no_content();
    app.get(&url)
        .acting_as(&admin)
        .await
        .assert_json_path("unread_count", 0)
        .assert_json_path("customer.id", customer.id)
        .assert_json_path("can_reply", true);

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn a_number_no_store_connected_is_ignored(app: Application) -> laravel::Result<()> {
    let mut payload = incoming_text("wamid.1", "Hola");
    payload["entry"][0]["changes"][0]["value"]["metadata"]["phone_number_id"] = json!("999");

    notify(&app, &payload).await.assert_ok();

    assert_eq!(Conversation::query().count().await?, 0);
    let event = WhatsappWebhookEvent::query().first().await?.unwrap();
    assert_eq!(event.processing_status, WebhookProcessing::Ignored);

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn a_seller_answers_a_waiting_conversation_and_takes_it(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(GRAPH_MESSAGES, accepted);
    let (tenant, _admin) = connected_store(&app).await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let beto = member_of(&tenant, Role::Seller).await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;
    let url = format!("/panel/api/conversations/{}", conversation.id);

    // Waiting for someone: every seller sees it.
    for seller in [&ana, &beto] {
        app.get("/panel/api/conversations")
            .acting_as(seller)
            .await
            .assert_json_path("data.0.id", conversation.id);
    }

    app.post(format!("{url}/messages"))
        .acting_as(&ana)
        .json(json!({ "body": "¡Hola Rosa! Sí, nos queda una." }))
        .await
        .assert_created()
        .assert_json_path("direction", "outbound")
        .assert_json_path("delivery_status", "accepted")
        .assert_json_path("author.id", ana.id);
    http.assert_sent(|request| {
        let sent = request.data();
        request.has_header("authorization", &format!("Bearer {ACCESS_TOKEN}"))
            && sent["messaging_product"] == "whatsapp"
            && sent["to"] == format!("+{CONTACT}")
            && sent["type"] == "text"
            && sent["text"]["body"] == "¡Hola Rosa! Sí, nos queda una."
    });

    let conversation = Conversation::find_or_fail(conversation.id).await?;
    assert_eq!(conversation.assigned_user_id, Some(ana.id));
    // Now it's Ana's: Beto no longer sees it nor can write in it.
    app.get(&url).acting_as(&beto).await.assert_not_found();
    app.post(format!("{url}/messages"))
        .acting_as(&beto)
        .json(json!({ "body": "Hola" }))
        .await
        .assert_not_found();
    app.get("/panel/api/conversations")
        .acting_as(&beto)
        .await
        .assert_json_path("total", 0);
    // Nor can Ana hand it over; only an administrator reassigns.
    app.patch(&url)
        .acting_as(&ana)
        .json(json!({ "assigned_user_id": beto.id }))
        .await
        .assert_invalid(&["assigned_user_id"]);

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn delivery_statuses_only_move_forward(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(GRAPH_MESSAGES, accepted);
    let (_tenant, admin) = connected_store(&app).await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;
    let sent = app
        .post(format!("/panel/api/conversations/{}/messages", conversation.id))
        .acting_as(&admin)
        .json(json!({ "body": "Hola" }))
        .await
        .json();
    let message_id = sent["id"].as_u64().unwrap();
    let delivery_status = async || -> laravel::Result<MessageStatus> {
        Ok(WhatsappMessage::find_or_fail(message_id).await?.delivery_status)
    };

    notify(&app, &status("wamid.saliente-1", "delivered")).await.assert_ok();
    assert_eq!(delivery_status().await?, MessageStatus::Delivered);
    // Late or out of order: never back.
    notify(&app, &status("wamid.saliente-1", "sent")).await.assert_ok();
    assert_eq!(delivery_status().await?, MessageStatus::Delivered);
    notify(&app, &status("wamid.saliente-1", "read")).await.assert_ok();
    assert_eq!(delivery_status().await?, MessageStatus::Read);
    notify(&app, &status("wamid.saliente-1", "failed")).await.assert_ok();
    assert_eq!(delivery_status().await?, MessageStatus::Read);

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn a_failed_delivery_keeps_metas_reason(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(GRAPH_MESSAGES, accepted);
    let (_tenant, admin) = connected_store(&app).await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;
    app.post(format!("/panel/api/conversations/{}/messages", conversation.id))
        .acting_as(&admin)
        .json(json!({ "body": "Hola" }))
        .await
        .assert_created();

    let mut failed = status("wamid.saliente-1", "failed");
    failed["entry"][0]["changes"][0]["value"]["statuses"][0]["errors"] = json!([{
        "code": 131026,
        "title": "Message undeliverable",
        "message": "Message undeliverable",
        "error_data": { "details": "El destinatario no puede recibir este mensaje." },
    }]);
    notify(&app, &failed).await.assert_ok();

    let message = WhatsappMessage::query()
        .filter(WhatsappMessage::provider_message_id.eq("wamid.saliente-1"))
        .first()
        .await?
        .unwrap();
    assert_eq!(message.delivery_status, MessageStatus::Failed);
    assert_eq!(
        message.error_message.as_deref(),
        Some("El destinatario no puede recibir este mensaje.")
    );

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn replies_wait_for_the_contact_after_24_hours(app: Application) -> laravel::Result<()> {
    let http = client::fake().with(GRAPH_MESSAGES, accepted);
    let (_tenant, admin) = connected_store(&app).await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;
    let url = format!("/panel/api/conversations/{}", conversation.id);

    app.travel(25.hours());
    app.get(&url)
        .acting_as(&admin)
        .await
        .assert_json_path("can_reply", false);
    app.post(format!("{url}/messages"))
        .acting_as(&admin)
        .json(json!({ "body": "¿Sigues interesada?" }))
        .await
        .assert_invalid(&["body"]);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn a_refused_reply_is_kept_as_failed(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        GRAPH_MESSAGES,
        client::response().status(400).json(json!({
            "error": {
                "message": "(#131030) Recipient phone number not in allowed list",
                "type": "OAuthException",
                "code": 131030,
                "error_data": { "messaging_product": "whatsapp", "details": "Recipient phone number not in allowed list" },
                "fbtrace_id": "Az8or2yhqkZfEZ-_4Qn_Bam",
            }
        })),
    );
    let (_tenant, admin) = connected_store(&app).await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;

    app.post(format!("/panel/api/conversations/{}/messages", conversation.id))
        .acting_as(&admin)
        .json(json!({ "body": "Hola" }))
        .await
        .assert_created()
        .assert_json_path("delivery_status", "failed")
        .assert_json_path(
            "error_message",
            "WhatsApp rechazó el mensaje: Recipient phone number not in allowed list",
        );

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn conversations_stay_inside_their_store(app: Application) -> laravel::Result<()> {
    let (_tenant, _admin) = connected_store(&app).await?;
    let other_store = Tenant::factory().create().await?;
    let outsider = member_of(&other_store, Role::Admin).await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;

    app.get(format!("/panel/api/conversations/{}", conversation.id))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.get("/panel/api/conversations")
        .acting_as(&outsider)
        .await
        .assert_json_path("total", 0);
    // Nor can another store claim the same number.
    app.put("/panel/api/whatsapp-account")
        .acting_as(&outsider)
        .json(json!({ "phone_number_id": PHONE_NUMBER_ID, "access_token": "otro" }))
        .await
        .assert_invalid(&["phone_number_id"]);

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn the_access_token_stays_secret(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = connected_store(&app).await?;
    let seller = member_of(&tenant, Role::Seller).await?;

    app.get("/panel/api/whatsapp-account")
        .acting_as(&seller)
        .await
        .assert_forbidden();
    let response = app.get("/panel/api/whatsapp-account").acting_as(&admin).await;
    response
        .assert_ok()
        .assert_json_path("phone_number_id", PHONE_NUMBER_ID)
        .assert_json_path("has_token", true)
        .assert_json_path("webhook_ready", true);
    assert!(!response.text().contains(ACCESS_TOKEN));

    let account = WhatsappAccount::query().first().await?.unwrap();
    assert_ne!(account.access_token, ACCESS_TOKEN);
    let trail = AuditLog::query().get().await?;
    assert!(
        !serde_json::to_string(&trail.iter().map(|log| &log.metadata_json).collect::<Vec<_>>())?.contains(ACCESS_TOKEN)
    );

    // Saved again without a token: the one stored stays.
    app.put("/panel/api/whatsapp-account")
        .acting_as(&admin)
        .json(json!({ "phone_number_id": PHONE_NUMBER_ID, "display_phone_number": "+51 999 888 777" }))
        .await
        .assert_ok();
    assert_eq!(
        WhatsappAccount::query().first().await?.unwrap().access_token,
        account.access_token
    );

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn an_admin_links_the_conversation_and_hands_it_over(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = connected_store(&app).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let other_store = Tenant::factory().create().await?;
    let foreign_customer = Customer::factory()
        .for_(Customer::tenant, &other_store)
        .create()
        .await?;
    let customer = create!(Customer {
        tenant_id: tenant.id,
        document_type: app::models::DocumentType::Dni,
        document_number: "45678912",
        first_name: Some("Rosa"),
        source: app::models::ContactSource::Whatsapp,
    })
    .await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;
    let url = format!("/panel/api/conversations/{}", conversation.id);

    app.patch(&url)
        .acting_as(&admin)
        .json(json!({ "customer_id": foreign_customer.id }))
        .await
        .assert_invalid(&["customer_id"]);
    app.patch(&url)
        .acting_as(&admin)
        .json(json!({ "customer_id": customer.id, "assigned_user_id": seller.id, "status": "pending" }))
        .await
        .assert_ok()
        .assert_json_path("customer.label", "Rosa")
        .assert_json_path("assignee.id", seller.id)
        .assert_json_path("status", "pending");

    let trail = AuditLog::query().get().await?;
    assert!(
        trail
            .iter()
            .any(|log| log.entity_id == conversation.id && serde_json::to_value(log.action).unwrap() == "reassigned")
    );

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn a_seller_registers_a_new_contact_as_their_customer(app: Application) -> laravel::Result<()> {
    let (tenant, _) = connected_store(&app).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    notify(&app, &incoming_text("wamid.entrante-1", "Hola, quiero cotizar"))
        .await
        .assert_ok();
    let conversation = only_conversation().await?;
    assert_eq!(conversation.customer_id, None);
    let url = format!("/panel/api/conversations/{}/customer", conversation.id);
    let rosa =
        json!({ "document_type": "dni", "document_number": "45678912", "first_name": "Rosa", "last_name": "Quispe" });

    app.post(&url)
        .acting_as(&seller)
        .json(json!({ "document_type": "dni", "document_number": "45678912" }))
        .await
        .assert_invalid(&["first_name", "last_name"]);
    app.post(&url)
        .acting_as(&seller)
        .json(rosa.clone())
        .await
        .assert_created()
        .assert_json_path("customer.label", "Rosa Quispe");

    let customer = Customer::query().first().await?.expect("the contact is a customer");
    assert_eq!(customer.tenant_id, tenant.id);
    assert_eq!(customer.whatsapp_phone.as_deref(), Some("+51987654321"));
    assert_eq!(customer.source, app::models::ContactSource::Whatsapp);
    assert_eq!(customer.assigned_user_id, Some(seller.id));
    assert_eq!(only_conversation().await?.customer_id, Some(customer.id));

    app.post(&url)
        .acting_as(&seller)
        .json(json!({ "document_type": "dni", "document_number": "45678913", "first_name": "Otra", "last_name": "Persona" }))
        .await
        .assert_invalid(&["document_number"]);
    assert_eq!(Customer::query().count().await?, 1);

    app.get(format!("/panel/api/conversations?customer_id={}", customer.id))
        .acting_as(&seller)
        .await
        .assert_ok()
        .assert_json_path("data.0.id", conversation.id);

    Ok(())
}

fn incoming_photo(id: &str, media_id: &str) -> serde_json::Value {
    envelope(json!({
        "contacts": [{ "profile": { "name": "Rosa Quispe" }, "wa_id": CONTACT }],
        "messages": [{
            "from": CONTACT,
            "id": id,
            "timestamp": laravel::now().timestamp().as_second().to_string(),
            "type": "image",
            "image": { "id": media_id, "mime_type": "image/jpeg", "sha256": "abc", "caption": "Este modelo" },
        }],
    }))
}

const PHOTO: &[u8] = b"foto de prueba";

#[laravel::test(app = app_with_meta)]
async fn a_photo_is_kept_and_shown_only_inside_its_store(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (_, admin) = connected_store(&app).await?;
    let other_store = Tenant::factory().create().await?;
    let stranger = member_of(&other_store, Role::Admin).await?;
    let http = client::fake()
        .with(
            "graph.facebook.com/v27.0/media-foto-1*",
            json!({
                "messaging_product": "whatsapp",
                "url": "https://lookaside.fbsbx.com/whatsapp_business/attachments/?mid=1",
                "mime_type": "image/jpeg",
                "sha256": "abc",
                "file_size": PHOTO.len(),
                "id": "media-foto-1",
            }),
        )
        .with(
            "lookaside.fbsbx.com/whatsapp_business/attachments/*",
            client::response().header("content-type", "image/jpeg").body(PHOTO),
        );

    notify(&app, &incoming_photo("wamid.foto-1", "media-foto-1"))
        .await
        .assert_ok();
    let message = WhatsappMessage::query().first().await?.expect("the photo is stored");
    assert_eq!(message.media_status, Some(MediaStatus::Pending));
    assert_eq!(message.body.as_deref(), Some("Este modelo"));

    assert_eq!(download_pending_media(20).await?, 1);
    http.assert_sent(|request| {
        request.url().contains("graph.facebook.com/v27.0/media-foto-1")
            && request.url().contains("phone_number_id=106540352242922")
            && request.has_header("authorization", &format!("Bearer {ACCESS_TOKEN}"))
    });
    http.assert_sent(|request| {
        request.url().contains("lookaside.fbsbx.com")
            && request.has_header("authorization", &format!("Bearer {ACCESS_TOKEN}"))
    });

    let message = WhatsappMessage::find_or_fail(message.id).await?;
    assert_eq!(message.media_status, Some(MediaStatus::Ready));
    let path = message.media_path.clone().expect("the photo has a copy");
    assert!(path.ends_with(".jpg"));
    disk.assert_contents(&path, PHOTO).await;
    assert_eq!(download_pending_media(20).await?, 0);

    let conversation = only_conversation().await?;
    app.get(format!("/panel/api/conversations/{}/messages", conversation.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("data.0.media.status", "ready")
        .assert_json_path(
            "data.0.media.url",
            format!("/panel/api/whatsapp-messages/{}/media", message.id),
        );
    let media_url = format!("/panel/api/whatsapp-messages/{}/media", message.id);
    let response = app.get(&media_url).acting_as(&admin).await;
    response.assert_ok();
    assert_eq!(response.text().as_bytes(), PHOTO);
    app.get(&media_url).acting_as(&stranger).await.assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_meta)]
async fn a_file_meta_wont_hand_over_is_given_up_after_a_few_tries(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    connected_store(&app).await?;
    let _http = client::fake().with(
        "graph.facebook.com/v27.0/media-perdida*",
        client::response()
            .status(404)
            .json(json!({ "error": { "message": "Unsupported get request.", "code": 100 } })),
    );
    notify(&app, &incoming_photo("wamid.foto-2", "media-perdida"))
        .await
        .assert_ok();

    for _ in 0..app::models::MEDIA_ATTEMPTS {
        assert_eq!(download_pending_media(20).await?, 0);
    }

    let message = WhatsappMessage::query().first().await?.expect("the photo is stored");
    assert_eq!(message.media_status, Some(MediaStatus::Failed));
    assert_eq!(message.media_attempts, app::models::MEDIA_ATTEMPTS);
    assert!(
        message
            .media_error
            .clone()
            .unwrap_or_default()
            .contains("Unsupported get request."),
        "{:?}",
        message.media_error
    );
    assert!(message.media_path.is_none());

    Ok(())
}
