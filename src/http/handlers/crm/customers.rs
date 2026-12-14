use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::pagination::Paginator;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use super::{
    UserSummary, assignee_for_new, audit_reassignment, clean, ensure_can_reassign, ensure_visible, restricted_to,
};
use crate::http::tenancy::Tenancy;
use crate::models::{Activity, AuditEntity, ContactSource, Customer, DocumentType, Order, PaymentStatus, Permission};

#[laravel::query]
pub struct CustomerFilters {
    #[default]
    search: String,
    source: Option<ContactSource>,
    assigned_user_id: Option<u64>,
    #[default = 1]
    #[validate(min_value(1))]
    page: u64,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    per_page: u32,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewCustomer {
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
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido, por ejemplo 987 654 321."))]
    phone: Option<String>,
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un WhatsApp válido, por ejemplo 987 654 321."))]
    whatsapp_phone: Option<String>,
    #[validate(one_of("web", "whatsapp", "referral", "social", "campaign", "manual"))]
    source: Option<ContactSource>,
    #[validate(max_length(2000))]
    notes: Option<String>,
    assigned_user_id: Option<u64>,
}

/// The document is the customer's identity and stays as registered; everything else may change.
#[laravel::input]
#[validate(authenticated)]
pub struct CustomerChanges {
    #[validate(max_length(80))]
    first_name: Sometimes<Option<String>>,
    #[validate(max_length(80))]
    last_name: Sometimes<Option<String>>,
    #[validate(max_length(200))]
    business_name: Sometimes<Option<String>>,
    #[transform(lowercase)]
    #[validate(email.message("Ingresa un correo válido."), max_length(160))]
    email: Sometimes<Option<String>>,
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un teléfono válido, por ejemplo 987 654 321."))]
    phone: Sometimes<Option<String>>,
    #[validate(regex(r"\A\+?[0-9 ]{9,15}\z").message("Ingresa un WhatsApp válido, por ejemplo 987 654 321."))]
    whatsapp_phone: Sometimes<Option<String>>,
    #[validate(max_length(2000))]
    notes: Sometimes<Option<String>>,
    assigned_user_id: Sometimes<Option<u64>>,
}

#[derive(Serialize)]
pub struct CustomerListItem {
    id: u64,
    name: String,
    document_type: DocumentType,
    masked_document: String,
    phone: Option<String>,
    email: Option<String>,
    source: ContactSource,
    assignee: Option<UserSummary>,
    last_activity_at: Option<Timestamp>,
    paid_orders_count: u64,
    total_purchased: Decimal,
}

#[derive(Serialize)]
pub struct CustomerDetail {
    id: u64,
    name: String,
    document_type: DocumentType,
    document_number: String,
    first_name: Option<String>,
    last_name: Option<String>,
    business_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    whatsapp_phone: Option<String>,
    notes: Option<String>,
    source: ContactSource,
    assignee: Option<UserSummary>,
    last_activity_at: Option<Timestamp>,
    paid_orders_count: u64,
    total_purchased: Decimal,
    created_at: Timestamp,
}

pub async fn index(
    tenancy: Tenancy,
    Query(filters): Query<CustomerFilters>,
) -> laravel::Result<Json<Paginator<CustomerListItem>>> {
    tenancy.authorize(Permission::ViewCrm)?;

    let mut customers = with_summary(Customer::query())
        .filter(Customer::tenant_id.eq(tenancy.tenant_id()))
        .order_by(Customer::id.desc());

    if let Some(user_id) = restricted_to(&tenancy) {
        customers = customers.filter(Customer::assigned_user_id.eq(user_id));
    } else if let Some(user_id) = filters.assigned_user_id {
        customers = customers.filter(Customer::assigned_user_id.eq(user_id));
    }

    let search = filters.search.trim();
    if !search.is_empty() {
        customers = customers.filter(
            Customer::first_name.contains(search)
                | Customer::last_name.contains(search)
                | Customer::business_name.contains(search)
                | Customer::document_number.contains(search)
                | Customer::phone.contains(search)
                | Customer::email.contains(search),
        );
    }
    if let Some(source) = filters.source {
        customers = customers.filter(Customer::source.eq(source));
    }

    let page = customers
        .paginate(filters.per_page.into())
        .page(Some(filters.page))
        .await?;

    Ok(Json(page.map(|customer| CustomerListItem {
        name: customer.display_name(),
        masked_document: customer.masked_document(),
        assignee: customer.assignee.as_ref().map(UserSummary::from),
        last_activity_at: customer.activities.max(Activity::occurred_at),
        paid_orders_count: customer.orders.count(),
        total_purchased: customer.orders.sum(Order::grand_total),
        id: customer.id,
        document_type: customer.document_type,
        phone: customer.phone,
        email: customer.email,
        source: customer.source,
    })))
}

pub async fn store(
    tenancy: Tenancy,
    Valid(input): Valid<NewCustomer>,
) -> laravel::Result<(StatusCode, Json<CustomerDetail>)> {
    tenancy.authorize(Permission::ViewCrm)?;

    let document_number = input.document_number.trim();
    if let Some(message) = input.document_type.number_error(document_number) {
        invalid!(document_number => message);
    }
    let assigned_user_id = assignee_for_new(&tenancy, input.assigned_user_id).await?;

    let customer = register(
        tenancy.tenant_id(),
        NewIdentity {
            document_type: input.document_type,
            document_number,
            first_name: clean(input.first_name.as_deref()),
            last_name: clean(input.last_name.as_deref()),
            business_name: clean(input.business_name.as_deref()),
            email: clean(input.email.as_deref()),
            phone: clean(input.phone.as_deref()),
            whatsapp_phone: clean(input.whatsapp_phone.as_deref()).or(clean(input.phone.as_deref())),
            notes: clean(input.notes.as_deref()),
            source: input.source.unwrap_or(ContactSource::Manual),
            assigned_user_id,
        },
    )
    .await?;

    Ok((StatusCode::CREATED, Json(detail(customer.id).await?)))
}

pub async fn show(tenancy: Tenancy, customer: Customer) -> laravel::Result<Json<CustomerDetail>> {
    ensure_visible(&tenancy, customer.tenant_id, customer.assigned_user_id)?;

    Ok(Json(detail(customer.id).await?))
}

pub async fn update(
    tenancy: Tenancy,
    customer: Customer,
    Valid(input): Valid<CustomerChanges>,
) -> laravel::Result<Json<CustomerDetail>> {
    ensure_visible(&tenancy, customer.tenant_id, customer.assigned_user_id)?;

    if let Some(assigned_user_id) = input.assigned_user_id.present() {
        ensure_can_reassign(&tenancy, *assigned_user_id).await?;
    }

    let mut next = customer.clone();
    let text =
        |field: &Sometimes<Option<String>>| field.present().map(|value| clean(value.as_deref()).map(str::to_string));
    for (field, value) in [
        (&mut next.first_name, text(&input.first_name)),
        (&mut next.last_name, text(&input.last_name)),
        (&mut next.business_name, text(&input.business_name)),
        (&mut next.email, text(&input.email)),
        (&mut next.phone, text(&input.phone)),
        (&mut next.whatsapp_phone, text(&input.whatsapp_phone)),
        (&mut next.notes, text(&input.notes)),
    ] {
        if let Some(value) = value {
            *field = value;
        }
    }
    if let Some(assigned_user_id) = input.assigned_user_id.present() {
        next.assigned_user_id = *assigned_user_id;
    }

    if next.document_type == DocumentType::Ruc {
        if next.business_name.is_none() {
            invalid!(business_name => "Ingresa la razón social.");
        }
    } else if next.first_name.is_none() || next.last_name.is_none() {
        invalid!(first_name => "Ingresa los nombres y apellidos.");
    }

    let previous_owner = customer.assigned_user_id;
    let mut customer = customer;
    update!(customer {
        first_name: next.first_name,
        last_name: next.last_name,
        business_name: next.business_name,
        email: next.email,
        phone: next.phone,
        whatsapp_phone: next.whatsapp_phone,
        notes: next.notes,
        assigned_user_id: next.assigned_user_id,
    })
    .await?;
    audit_reassignment(
        &tenancy,
        (AuditEntity::Customer, customer.id),
        previous_owner,
        customer.assigned_user_id,
    )
    .await?;

    Ok(Json(detail(customer.id).await?))
}

pub struct NewIdentity<'a> {
    pub document_type: DocumentType,
    pub document_number: &'a str,
    pub first_name: Option<&'a str>,
    pub last_name: Option<&'a str>,
    pub business_name: Option<&'a str>,
    pub email: Option<&'a str>,
    pub phone: Option<&'a str>,
    pub whatsapp_phone: Option<&'a str>,
    pub notes: Option<&'a str>,
    pub source: ContactSource,
    pub assigned_user_id: Option<u64>,
}

/// Registers a customer, refusing a document the tenant already has.
pub async fn register(tenant_id: u64, identity: NewIdentity<'_>) -> laravel::Result<Customer> {
    if find_by_document(tenant_id, identity.document_type, identity.document_number)
        .await?
        .is_some()
    {
        invalid!(document_number => "Ya existe un cliente con ese documento.");
    }

    create!(Customer {
        tenant_id,
        document_type: identity.document_type,
        document_number: identity.document_number,
        first_name: identity.first_name,
        last_name: identity.last_name,
        business_name: identity.business_name,
        email: identity.email,
        phone: identity.phone,
        whatsapp_phone: identity.whatsapp_phone,
        notes: identity.notes,
        source: identity.source,
        assigned_user_id: identity.assigned_user_id,
    })
    .await
}

pub async fn find_by_document(
    tenant_id: u64,
    document_type: DocumentType,
    document_number: &str,
) -> laravel::Result<Option<Customer>> {
    Customer::query()
        .filter(
            Customer::tenant_id.eq(tenant_id)
                & Customer::document_type.eq(document_type)
                & Customer::document_number.eq(document_number),
        )
        .first()
        .await
}

fn with_summary(query: laravel::db::Builder<Customer>) -> laravel::db::Builder<Customer> {
    let paid = || Customer::orders.query(|orders| orders.filter(Order::payment_status.eq(PaymentStatus::Paid)));

    query
        .with(Customer::assignee)
        .with_count(paid())
        .with_sum(paid(), Order::grand_total)
        .with_max(Customer::activities, Activity::occurred_at)
}

async fn detail(id: u64) -> laravel::Result<CustomerDetail> {
    let customer = with_summary(Customer::query()).find_or_fail(id).await?;

    Ok(CustomerDetail {
        name: customer.display_name(),
        assignee: customer.assignee.as_ref().map(UserSummary::from),
        last_activity_at: customer.activities.max(Activity::occurred_at),
        paid_orders_count: customer.orders.count(),
        total_purchased: customer.orders.sum(Order::grand_total),
        id: customer.id,
        document_type: customer.document_type,
        document_number: customer.document_number,
        first_name: customer.first_name,
        last_name: customer.last_name,
        business_name: customer.business_name,
        email: customer.email,
        phone: customer.phone,
        whatsapp_phone: customer.whatsapp_phone,
        notes: customer.notes,
        source: customer.source,
        created_at: customer.created_at,
    })
}
