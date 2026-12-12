use laravel::db;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use super::customers::{NewIdentity, find_by_document, register};
use super::{clean, ensure_visible, restricted_to};
use crate::http::tenancy::Tenancy;
use crate::models::{Activity, DocumentType, Lead, LeadStatus, Opportunity, OpportunityStage};

/// What turns a lead into a customer: the document that identifies them, and optionally the
/// opportunity the lead becomes.
#[laravel::input]
#[validate(authenticated)]
pub struct NewConversion {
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
    create_opportunity: Option<bool>,
    #[validate(max_length(160))]
    opportunity_title: Option<String>,
    #[validate(min_value(0), max_value(9_999_999_999))]
    opportunity_amount: Option<Decimal>,
}

#[derive(Serialize)]
pub struct Conversion {
    customer_id: u64,
    opportunity_id: Option<u64>,
    /// Whether the document matched a customer the tenant already had.
    existing_customer: bool,
}

pub async fn store(
    tenancy: Tenancy,
    lead: Lead,
    Valid(input): Valid<NewConversion>,
) -> laravel::Result<(StatusCode, Json<Conversion>)> {
    ensure_visible(&tenancy, lead.tenant_id, lead.assigned_user_id)?;

    let document_number = input.document_number.trim();
    if let Some(message) = input.document_type.number_error(document_number) {
        invalid!(document_number => message);
    }
    let opportunity_title = clean(input.opportunity_title.as_deref())
        .unwrap_or(&lead.title)
        .to_string();
    if input.create_opportunity == Some(true) && input.opportunity_amount.is_none() && lead.estimated_value.is_none() {
        invalid!(opportunity_amount => "Ingresa el monto estimado de la oportunidad.");
    }

    let conversion = db::transaction(async |_| {
        let mut lead = Lead::query().lock_for_update().find_or_fail(lead.id).await?;
        match lead.status {
            LeadStatus::Converted => invalid!(status => "Este prospecto ya fue convertido en cliente."),
            LeadStatus::Discarded => invalid!(status => "Reabre el prospecto antes de convertirlo."),
            _ => {}
        }

        let existing = find_by_document(lead.tenant_id, input.document_type, document_number).await?;
        let existing_customer = existing.is_some();
        let customer = match existing {
            // The customer's own record wins: converting never overwrites what is already known.
            Some(customer) => {
                if let Some(user_id) = restricted_to(&tenancy)
                    && customer.assigned_user_id != Some(user_id)
                {
                    invalid!(document_number => "Ese documento ya es cliente de otro vendedor. Pide a un administrador que lo reasigne.");
                }
                customer
            }
            None => {
                register(
                    lead.tenant_id,
                    NewIdentity {
                        document_type: input.document_type,
                        document_number,
                        first_name: clean(input.first_name.as_deref()),
                        last_name: clean(input.last_name.as_deref()),
                        business_name: clean(input.business_name.as_deref()).or(lead.company_name.as_deref()),
                        email: lead.email.as_deref(),
                        phone: lead.phone.as_deref(),
                        whatsapp_phone: lead.phone.as_deref(),
                        notes: lead.notes.as_deref(),
                        source: lead.source,
                        assigned_user_id: lead.assigned_user_id,
                    },
                )
                .await?
            }
        };

        let activities = Activity::query().filter(Activity::lead_id.eq(lead.id)).get().await?;
        for mut activity in activities {
            update!(activity { customer_id: Some(customer.id) }).await?;
        }

        let opportunity_id = if input.create_opportunity == Some(true) {
            let opportunity = create!(Opportunity {
                tenant_id: lead.tenant_id,
                customer_id: customer.id,
                lead_id: Some(lead.id),
                title: opportunity_title.as_str(),
                stage: OpportunityStage::Qualified,
                estimated_amount: input
                    .opportunity_amount
                    .clone()
                    .or(lead.estimated_value.clone())
                    .unwrap_or_default(),
                assigned_user_id: lead.assigned_user_id,
            })
            .await?;
            Some(opportunity.id)
        } else {
            None
        };

        update!(lead {
            status: LeadStatus::Converted,
            customer_id: Some(customer.id),
            document_type: Some(input.document_type),
            document_number: Some(document_number),
            converted_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(Conversion {
            customer_id: customer.id,
            opportunity_id,
            existing_customer,
        })
    })
    .await?;

    Ok((StatusCode::CREATED, Json(conversion)))
}
