use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use super::{
    UserSummary, assignee_for_new, audit_reassignment, clean, ensure_can_reassign, ensure_visible, restricted_to,
};
use crate::http::tenancy::Tenancy;
use crate::models::{AuditEntity, ContactSource, DocumentType, Lead, LeadStatus, Permission};

#[laravel::query]
pub struct LeadFilters {
    #[default]
    search: String,
    status: Option<LeadStatus>,
    source: Option<ContactSource>,
    assigned_user_id: Option<u64>,
    customer_id: Option<u64>,
    /// Only open leads whose follow-up is today or overdue.
    #[default]
    follow_up_due: bool,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewLead {
    #[validate(required.message("Describe qué busca el prospecto."), max_length(160))]
    title: String,
    #[validate(required.message("Ingresa el nombre del contacto."), max_length(160))]
    contact_name: String,
    #[validate(max_length(200))]
    company_name: Option<String>,
    document_type: Option<DocumentType>,
    #[transform(uppercase)]
    #[validate(
        required_with(document_type).message("Ingresa el número de documento."),
        max_length(20)
    )]
    document_number: Option<String>,
    #[transform(lowercase)]
    #[validate(
        required_without(phone).message("Ingresa un teléfono o un correo."),
        email.message("Ingresa un correo válido."),
        max_length(160)
    )]
    email: Option<String>,
    #[validate(
        required_without(email).message("Ingresa un teléfono o un correo."),
        regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido, por ejemplo 987 654 321.")
    )]
    phone: Option<String>,
    #[validate(one_of("web", "whatsapp", "referral", "social", "campaign", "manual"))]
    source: Option<ContactSource>,
    #[validate(min_value(0), max_value(9_999_999_999))]
    estimated_value: Option<Decimal>,
    assigned_user_id: Option<u64>,
    next_follow_up_on: Option<Date>,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct LeadChanges {
    #[validate(required.message("Describe qué busca el prospecto."), max_length(160))]
    title: Sometimes<String>,
    #[validate(required.message("Ingresa el nombre del contacto."), max_length(160))]
    contact_name: Sometimes<String>,
    #[validate(max_length(200))]
    company_name: Sometimes<Option<String>>,
    #[transform(lowercase)]
    #[validate(email.message("Ingresa un correo válido."), max_length(160))]
    email: Sometimes<Option<String>>,
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido, por ejemplo 987 654 321."))]
    phone: Sometimes<Option<String>>,
    #[validate(one_of("new", "contacted", "qualified", "discarded").message("Para convertirlo en cliente usa «Convertir»."))]
    status: Sometimes<LeadStatus>,
    #[validate(min_value(0), max_value(9_999_999_999))]
    estimated_value: Sometimes<Option<Decimal>>,
    assigned_user_id: Sometimes<Option<u64>>,
    next_follow_up_on: Sometimes<Option<Date>>,
    #[validate(max_length(2000))]
    notes: Sometimes<Option<String>>,
}

#[derive(Serialize)]
pub struct LeadResource {
    id: u64,
    title: String,
    contact_name: String,
    company_name: Option<String>,
    document_type: Option<DocumentType>,
    document_number: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    source: ContactSource,
    status: LeadStatus,
    estimated_value: Option<Decimal>,
    assignee: Option<UserSummary>,
    next_follow_up_on: Option<Date>,
    notes: Option<String>,
    customer_id: Option<u64>,
    converted_at: Option<Timestamp>,
    created_at: Timestamp,
}

impl From<Lead> for LeadResource {
    fn from(lead: Lead) -> Self {
        Self {
            assignee: lead.assignee.as_ref().map(UserSummary::from),
            id: lead.id,
            title: lead.title,
            contact_name: lead.contact_name,
            company_name: lead.company_name,
            document_type: lead.document_type,
            document_number: lead.document_number,
            email: lead.email,
            phone: lead.phone,
            source: lead.source,
            status: lead.status,
            estimated_value: lead.estimated_value,
            next_follow_up_on: lead.next_follow_up_on,
            notes: lead.notes,
            customer_id: lead.customer_id,
            converted_at: lead.converted_at,
            created_at: lead.created_at,
        }
    }
}

pub fn today() -> laravel::Result<Date> {
    Ok(laravel::now().in_tz("America/Lima")?.date())
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<LeadFilters>,
) -> laravel::Result<Json<Paginator<LeadResource>>> {
    tenancy.authorize(Permission::ViewCrm)?;

    let mut leads = Lead::query()
        .with(Lead::assignee)
        .filter(Lead::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Lead::id.desc());

    if let Some(user_id) = restricted_to(&tenancy) {
        leads = leads.filter(Lead::assigned_user_id.eq(user_id));
    } else if let Some(user_id) = filters.assigned_user_id {
        leads = leads.filter(Lead::assigned_user_id.eq(user_id));
    }

    let search = filters.search.trim();
    if !search.is_empty() {
        leads = leads.filter(
            Lead::title.contains(search)
                | Lead::contact_name.contains(search)
                | Lead::company_name.contains(search)
                | Lead::phone.contains(search)
                | Lead::email.contains(search),
        );
    }
    if let Some(status) = filters.status {
        leads = leads.filter(Lead::status.eq(status));
    }
    if let Some(source) = filters.source {
        leads = leads.filter(Lead::source.eq(source));
    }
    if let Some(customer_id) = filters.customer_id {
        leads = leads.filter(Lead::customer_id.eq(customer_id));
    }
    if filters.follow_up_due {
        leads = leads
            .filter(Lead::status.is_in([LeadStatus::New, LeadStatus::Contacted, LeadStatus::Qualified]))
            .filter(Lead::next_follow_up_on.le(today()?));
    }

    let page = leads
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?
        .map(LeadResource::from);

    Ok(Json(page))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewLead>,
) -> laravel::Result<(StatusCode, Json<LeadResource>)> {
    tenancy.authorize(Permission::ViewCrm)?;

    let document_number = clean(input.document_number.as_deref());
    if let (Some(document_type), Some(number)) = (input.document_type, document_number)
        && let Some(message) = document_type.number_error(number)
    {
        invalid!(document_number => message);
    }
    let assigned_user_id = assignee_for_new(&tenancy, input.assigned_user_id).await?;

    let lead = create!(Lead {
        tenant_id: tenancy.tenant_id(),
        title: input.title.trim(),
        contact_name: input.contact_name.trim(),
        company_name: clean(input.company_name.as_deref()),
        document_type: input.document_type.filter(|_| document_number.is_some()),
        document_number,
        email: clean(input.email.as_deref()),
        phone: clean(input.phone.as_deref()),
        source: input.source.unwrap_or(ContactSource::Manual),
        status: LeadStatus::New,
        estimated_value: input.estimated_value,
        assigned_user_id,
        next_follow_up_on: input.next_follow_up_on,
        notes: clean(input.notes.as_deref()),
    })
    .await?;

    Ok((StatusCode::CREATED, Json(load(lead.id).await?.into())))
}

pub async fn show(tenancy: Tenancy, lead: Lead) -> laravel::Result<Json<LeadResource>> {
    ensure_visible(&tenancy, lead.tenant_id, lead.assigned_user_id)?;

    Ok(Json(load(lead.id).await?.into()))
}

pub async fn update(
    tenancy: Tenancy,
    mut lead: Lead,
    Valid(input): Valid<LeadChanges>,
) -> laravel::Result<Json<LeadResource>> {
    ensure_visible(&tenancy, lead.tenant_id, lead.assigned_user_id)?;
    let previous_owner = lead.assigned_user_id;

    if lead.status == LeadStatus::Converted
        && (input.status.present().is_some() || input.contact_name.present().is_some())
    {
        invalid!(status => "Este prospecto ya es cliente; edita sus datos en la ficha del cliente.");
    }
    if let Some(assigned_user_id) = input.assigned_user_id.present() {
        ensure_can_reassign(&tenancy, *assigned_user_id).await?;
        lead.assigned_user_id = *assigned_user_id;
    }

    let text =
        |field: &Sometimes<Option<String>>| field.present().map(|value| clean(value.as_deref()).map(str::to_string));
    if let Some(title) = input.title.present() {
        lead.title = title.trim().to_string();
    }
    if let Some(contact_name) = input.contact_name.present() {
        lead.contact_name = contact_name.trim().to_string();
    }
    if let Some(company_name) = text(&input.company_name) {
        lead.company_name = company_name;
    }
    if let Some(email) = text(&input.email) {
        lead.email = email;
    }
    if let Some(phone) = text(&input.phone) {
        lead.phone = phone;
    }
    if let Some(notes) = text(&input.notes) {
        lead.notes = notes;
    }
    if let Some(status) = input.status.present() {
        lead.status = *status;
    }
    if let Some(estimated_value) = input.estimated_value.present() {
        lead.estimated_value = estimated_value.clone();
    }
    if let Some(next_follow_up_on) = input.next_follow_up_on.present() {
        lead.next_follow_up_on = *next_follow_up_on;
    }

    if lead.email.is_none() && lead.phone.is_none() {
        invalid!(phone => "Ingresa un teléfono o un correo.");
    }

    let mut saved = load(lead.id).await?;
    update!(saved {
        title: lead.title,
        contact_name: lead.contact_name,
        company_name: lead.company_name,
        email: lead.email,
        phone: lead.phone,
        notes: lead.notes,
        status: lead.status,
        estimated_value: lead.estimated_value,
        next_follow_up_on: lead.next_follow_up_on,
        assigned_user_id: lead.assigned_user_id,
    })
    .await?;
    audit_reassignment(
        &tenancy,
        (AuditEntity::Lead, lead.id),
        previous_owner,
        lead.assigned_user_id,
    )
    .await?;

    Ok(Json(load(lead.id).await?.into()))
}

async fn load(id: u64) -> laravel::Result<Lead> {
    Lead::query().with(Lead::assignee).find_or_fail(id).await
}
