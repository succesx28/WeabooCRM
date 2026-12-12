use laravel::db::{Json, seeder};
use laravel::model::create;
use laravel::numeric::Decimal;

use crate::models::{
    Category, InventoryMovement, Membership, MovementType, Product, ProductVariant, Role, StockChange, Tenant, User,
    VariantAttribute,
};

/// Local demo data. Every account's password is `password`.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let tenant = create!(Tenant::factory() {
        name: "Weaboo Demo",
        slug: "weaboo-demo",
    })
    .await?;

    let mut owner_id = None;
    for (name, email, role) in [
        ("Administrador Demo", "test@example.com", Role::SuperAdmin),
        ("Admin Operaciones", "admin@example.com", Role::Admin),
        ("Vendedor Demo", "vendedor@example.com", Role::Seller),
    ] {
        let user = create!(User::factory() { name, email }).await?;
        owner_id.get_or_insert(user.id);

        create!(Membership {
            tenant: &tenant,
            user: &user,
            role,
        })
        .await?;
    }

    catalog(&tenant, owner_id).await
}

/// A variant to seed: its name, its own price if any, and its starting stock.
type SeedVariant = (&'static str, Option<&'static str>, i32);
/// A product to seed: its name, base price and variants.
type SeedProduct = (&'static str, &'static str, &'static [SeedVariant]);

/// A small catalog: products with one or several variants, each with stock in the ledger.
async fn catalog(tenant: &Tenant, created_by: Option<u64>) -> laravel::Result<()> {
    let catalog: [(&str, &[SeedProduct]); 3] = [
        (
            "Figuras",
            &[
                ("Figura Naruto Uzumaki 18 cm", "89.90", &[("Estándar", None, 6)]),
                ("Figura Luffy Gear 5 25 cm", "149.00", &[("Estándar", None, 2)]),
            ],
        ),
        (
            "Polos",
            &[(
                "Polo Attack on Titan",
                "45.00",
                &[
                    ("Talla S", None, 4),
                    ("Talla M", None, 10),
                    ("Talla XL", Some("49.00"), 0),
                ],
            )],
        ),
        ("Tazas", &[("Taza Totoro 350 ml", "29.90", &[("Estándar", None, 15)])]),
    ];

    for (category_name, products) in catalog {
        let category = create!(Category {
            tenant_id: tenant.id,
            name: category_name,
            slug: Category::unique_slug(tenant.id, category_name).await?,
        })
        .await?;

        for (name, price, variants) in products {
            let product = create!(Product {
                tenant_id: tenant.id,
                category_id: Some(category.id),
                name: *name,
                slug: Product::unique_slug(tenant.id, name).await?,
                base_price: price.parse::<Decimal>()?,
                is_featured: variants.len() > 1,
            })
            .await?;

            for (variant_name, variant_price, stock) in variants.iter() {
                let attributes = match variant_name.strip_prefix("Talla ") {
                    Some(size) => vec![VariantAttribute {
                        name: "talla".into(),
                        value: size.into(),
                    }],
                    None => Vec::new(),
                };
                let attributes = Json(attributes);
                let variant = create!(ProductVariant {
                    tenant_id: tenant.id,
                    product_id: product.id,
                    name: *variant_name,
                    price: variant_price.map(str::parse::<Decimal>).transpose()?,
                    attributes,
                })
                .await?;

                if *stock > 0 {
                    InventoryMovement::record(
                        variant.id,
                        StockChange {
                            reference: None,
                            movement_type: MovementType::In,
                            quantity: *stock,
                            notes: Some("Stock inicial".into()),
                            created_by,
                        },
                    )
                    .await?;
                }
            }
        }
    }

    Ok(())
}
