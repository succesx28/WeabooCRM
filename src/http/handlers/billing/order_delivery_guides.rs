use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use super::order_documents::issue;
use super::sales_documents::DocumentResource;
use crate::http::handlers::crm::leads::today;
use crate::http::tenancy::Tenancy;
use crate::models::{
    Carrier, CompanySettings, Delivery, Driver, GuideDetails, Order, Permission, SalesDocumentType, TransportMode,
};

#[laravel::input]
#[validate(authenticated)]
pub struct NewGuide {
    #[validate(required.message("Indica cuándo empieza el traslado."))]
    transfer_start_date: Date,
    #[validate(
        required.message("Indica el peso bruto."),
        min_value(0.001).message("El peso debe ser mayor que cero."),
        max_value(1000000),
    )]
    gross_weight_kg: Decimal,
    #[validate(required.message("Indica el número de bultos."), min_value(1), max_value(10000))]
    packages: u32,
    #[validate(required.message("Elige el tipo de transporte."), invalid = "Elige un tipo de transporte válido.")]
    transport_mode: TransportMode,
    #[transform(uppercase)]
    #[validate(
        required.message("Ingresa la placa del vehículo."),
        regex(r"\A[A-Z0-9-]{5,8}\z").message("Ingresa una placa válida, por ejemplo ABC-123."),
    )]
    vehicle_plate: String,
    #[validate(required_if(transport_mode, "public").message("Ingresa el RUC del transportista."))]
    carrier_ruc: Option<String>,
    #[validate(
        required_if(transport_mode, "public").message("Ingresa la razón social del transportista."),
        max_length(200),
    )]
    carrier_name: Option<String>,
    #[validate(
        required_if(transport_mode, "private").message("Ingresa el DNI del conductor."),
        regex(r"\A[0-9]{8}\z").message("El DNI debe tener 8 dígitos."),
    )]
    driver_dni: Option<String>,
    #[validate(required_if(transport_mode, "private").message("Ingresa el nombre del conductor."), max_length(100))]
    driver_first_name: Option<String>,
    #[validate(required_if(transport_mode, "private").message("Ingresa los apellidos del conductor."), max_length(100))]
    driver_last_name: Option<String>,
    #[transform(uppercase)]
    #[validate(
        required_if(transport_mode, "private").message("Ingresa la licencia del conductor."),
        max_length(15),
    )]
    driver_license: Option<String>,
    #[validate(
        required.message("Ingresa el ubigeo de llegada."),
        regex(r"\A[0-9]{6}\z").message("El ubigeo tiene 6 dígitos."),
    )]
    arrival_ubigeo: String,
    #[validate(max_length(300))]
    arrival_address: Option<String>,
}

/// Issues the electronic remission guide (remitente) for the goods of a sale.
pub async fn store(
    tenancy: Tenancy,
    order: Order,
    Valid(input): Valid<NewGuide>,
) -> laravel::Result<(StatusCode, Json<DocumentResource>)> {
    tenancy.ensure_owns(order.tenant_id)?;
    tenancy.authorize(Permission::ManageOrders)?;

    if input.transfer_start_date < today()? {
        invalid!(transfer_start_date => "El traslado no puede empezar en una fecha pasada.");
    }
    let company = CompanySettings::query()
        .filter(CompanySettings::tenant_id.eq(order.tenant_id))
        .first()
        .await?;
    let Some(departure_ubigeo) = company.as_ref().and_then(|company| company.ubigeo.clone()) else {
        invalid!(arrival_ubigeo => "Completa el ubigeo del domicilio fiscal en Empresa y documentos: es el punto de partida.");
    };
    let departure_address = company.map(|company| company.fiscal_address).unwrap_or_default();

    let clean = |value: Option<String>| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    };
    let delivery = Delivery::query()
        .filter(Delivery::order_id.eq(order.id))
        .first()
        .await?;
    let Some(arrival_address) = clean(input.arrival_address)
        .or_else(|| delivery.map(|delivery| format!("{}, {}", delivery.address_text, delivery.district)))
    else {
        invalid!(arrival_address => "Ingresa la dirección de llegada.");
    };

    let carrier = match input.transport_mode {
        TransportMode::Public => {
            let ruc = clean(input.carrier_ruc).unwrap_or_default();
            if !crate::models::is_valid_ruc(&ruc) {
                invalid!(carrier_ruc => "El RUC del transportista no es válido.");
            }
            Some(Carrier {
                ruc,
                name: clean(input.carrier_name).unwrap_or_default(),
            })
        }
        TransportMode::Private => None,
    };
    let driver = match input.transport_mode {
        TransportMode::Private => Some(Driver {
            dni: clean(input.driver_dni).unwrap_or_default(),
            first_name: clean(input.driver_first_name).unwrap_or_default(),
            last_name: clean(input.driver_last_name).unwrap_or_default(),
            license: clean(input.driver_license).unwrap_or_default(),
        }),
        TransportMode::Public => None,
    };

    let guide = GuideDetails {
        transfer_start_date: input.transfer_start_date,
        gross_weight_kg: input.gross_weight_kg,
        packages: input.packages,
        transport_mode: input.transport_mode,
        vehicle_plate: input.vehicle_plate.replace('-', ""),
        carrier,
        driver,
        departure_ubigeo,
        departure_address,
        arrival_ubigeo: input.arrival_ubigeo,
        arrival_address,
    };

    issue(&tenancy, &order, SalesDocumentType::DeliveryGuide, Some(guide)).await
}
