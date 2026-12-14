//! Registers the contact of a conversation as a customer and links them in one step, for someone
//! who writes before being a customer.

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{ConversationResource, ensure_visible, load};
use crate::http::handlers::crm::customers::{NewIdentity, register};
use crate::http::handlers::crm::{assignee_for_new, clean, restricted_to};
use crate::http::tenancy::Tenancy;
use crate::models::{ContactSource, Conversation, DocumentType};

#[laravel::input]
#[validate(authenticated)]
pub struct ContactAsCustomer {
    #[validate(required.message("Elige el tipo de documento."))]
    document_type: DocumentType,
    #[transform(uppercase)]
    #[validate(required.message("Ingresa el número de documento."), max_length(20))]
    document_number: String,
    #[validate(
        required_unless(document_type, "ruc").message("Ingresa los nombres."),
        max_length(80)
    )]
    first_name: Option<String>,
    #[validate(
        required_unless(document_type, "ruc").message("Ingresa los apellidos."),
        max_length(80)
    )]
    last_name: Option<String>,
    #[validate(
        required_if(document_type, "ruc").message("Ingresa la razón social."),
        max_length(200)
    )]
    business_name: Option<String>,
    #[transform(lowercase)]
    #[validate(email.message("Ingresa un correo válido."), max_length(160))]
    email: Option<String>,
}

pub async fn store(
    tenancy: Tenancy,
    conversation: Conversation,
    Valid(input): Valid<ContactAsCustomer>,
) -> laravel::Result<(StatusCode, Json<ConversationResource>)> {
    ensure_visible(&tenancy, &conversation)?;
    if conversation.customer_id.is_some() {
        invalid!(document_number => "La conversación ya tiene un cliente vinculado.");
    }

    let document_number = input.document_number.trim();
    if let Some(message) = input.document_type.number_error(document_number) {
        invalid!(document_number => message);
    }
    // The customer goes to whoever answers the conversation; a seller registers them as their own.
    let assigned_user_id = match restricted_to(&tenancy) {
        Some(_) => assignee_for_new(&tenancy, None).await?,
        None => conversation.assigned_user_id,
    };
    let whatsapp_phone = format!("+{}", conversation.contact_wa_id);

    db::transaction(async |_| {
        let mut locked = Conversation::query()
            .lock_for_update()
            .find_or_fail(conversation.id)
            .await?;
        if locked.customer_id.is_some() {
            invalid!(document_number => "La conversación ya tiene un cliente vinculado.");
        }

        let customer = register(
            tenancy.tenant_id(),
            NewIdentity {
                document_type: input.document_type,
                document_number,
                first_name: clean(input.first_name.as_deref()),
                last_name: clean(input.last_name.as_deref()),
                business_name: clean(input.business_name.as_deref()),
                email: clean(input.email.as_deref()),
                phone: None,
                whatsapp_phone: Some(&whatsapp_phone),
                notes: None,
                source: ContactSource::Whatsapp,
                assigned_user_id,
            },
        )
        .await?;

        update!(locked {
            customer_id: Some(customer.id)
        })
        .await?;
        Ok(())
    })
    .await?;

    Ok((StatusCode::CREATED, Json(load(conversation.id).await?.into())))
}
