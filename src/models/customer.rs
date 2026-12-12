use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Activity, ContactSource, Opportunity, Order, Tenant, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DocumentType {
    Dni,
    Ce,
    Passport,
    Ruc,
}

impl DocumentType {
    /// Why `number` can't be a document of this type, if it can't.
    pub fn number_error(self, number: &str) -> Option<&'static str> {
        let digits = number.bytes().all(|byte| byte.is_ascii_digit());
        let alphanumeric = number.bytes().all(|byte| byte.is_ascii_alphanumeric());

        match self {
            DocumentType::Dni if !(number.len() == 8 && digits) => Some("El DNI debe tener 8 dígitos."),
            DocumentType::Ce if !((9..=12).contains(&number.len()) && alphanumeric) => {
                Some("El carné de extranjería debe tener entre 9 y 12 caracteres.")
            }
            DocumentType::Passport if !((6..=12).contains(&number.len()) && alphanumeric) => {
                Some("El pasaporte debe tener entre 6 y 12 letras o números.")
            }
            DocumentType::Ruc
                if !(number.len() == 11 && digits && ["10", "15", "17", "20"].contains(&&number[..2])) =>
            {
                Some("El RUC debe tener 11 dígitos y empezar con 10, 15, 17 o 20.")
            }
            _ => None,
        }
    }
}

/// A buyer of one tenant. Identified by document, since email and phone are often shared.
#[model]
pub struct Customer {
    pub id: u64,
    pub tenant_id: u64,
    pub document_type: DocumentType,
    pub document_number: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub business_name: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub whatsapp_phone: Option<String>,
    pub notes: Option<String>,
    pub source: ContactSource,
    pub assigned_user_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to(foreign_key = "assigned_user_id")]
    pub assignee: BelongsTo<Option<User>>,
    #[has_many]
    pub orders: HasMany<Order>,
    #[has_many]
    pub activities: HasMany<Activity>,
    #[has_many]
    pub opportunities: HasMany<Opportunity>,
}

impl Customer {
    /// The business name for a RUC, otherwise the person's full name.
    pub fn display_name(&self) -> String {
        if let Some(business_name) = self.business_name.as_deref().filter(|name| !name.is_empty())
            && self.document_type == DocumentType::Ruc
        {
            return business_name.to_string();
        }

        [self.first_name.as_deref(), self.last_name.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// The document with its middle hidden, for listings: `45****12`.
    pub fn masked_document(&self) -> String {
        let number = &self.document_number;
        if number.len() <= 4 {
            return "*".repeat(number.len());
        }

        format!(
            "{}{}{}",
            &number[..2],
            "*".repeat(number.len() - 4),
            &number[number.len() - 2..]
        )
    }
}

#[factory(Customer)]
pub struct CustomerFactory;

impl CustomerFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Customer> {
        create!(Customer {
            tenant: Tenant::factory(),
            document_type: DocumentType::Dni,
            document_number: format!("{:08}", fake.unique().number(10_000_000..=99_999_999u32)),
            first_name: Some(fake.first_name()),
            last_name: Some(fake.last_name()),
            phone: Some(format!("9{:08}", fake.number(0..=99_999_999u32))),
            source: ContactSource::Manual,
        })
    }
}
