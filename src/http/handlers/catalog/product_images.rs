use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::http::tenancy::Tenancy;
use crate::models::{Permission, Product, ProductImage, ProductVariant};

const DISK: &str = "public";
const MAX_IMAGES: u64 = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct NewImage {
    #[validate(
        required.message("Elige una imagen."),
        image.message("El archivo debe ser una imagen JPG, PNG, GIF o WebP."),
        max_kilobytes(4096).message("La imagen no debe pesar más de 4 MB."),
    )]
    image: UploadedFile,
    variant_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ImageChanges {
    is_primary: Sometimes<bool>,
    #[validate(min_value(0), max_value(1000))]
    sort_order: Sometimes<i32>,
}

#[derive(Serialize)]
pub struct ImageResource {
    id: u64,
    url: String,
    variant_id: Option<u64>,
    sort_order: i32,
    is_primary: bool,
}

impl ImageResource {
    pub async fn from_model(image: &ProductImage) -> laravel::Result<Self> {
        Ok(Self {
            id: image.id,
            url: public_url(&image.image_path).await?,
            variant_id: image.variant_id,
            sort_order: image.sort_order,
            is_primary: image.is_primary,
        })
    }
}

pub async fn public_url(path: &str) -> laravel::Result<String> {
    storage::disk(DISK)?.url(path).await
}

/// The URL of the first image of a list ordered with the primary image first.
pub async fn primary_image_url(images: &[ProductImage]) -> laravel::Result<Option<String>> {
    match images.first() {
        Some(image) => Ok(Some(public_url(&image.image_path).await?)),
        None => Ok(None),
    }
}

pub async fn store(
    tenancy: Tenancy,
    product: Product,
    Valid(input): Valid<NewImage>,
) -> laravel::Result<(StatusCode, Json<ImageResource>)> {
    tenancy.ensure_owns(product.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;

    let images = product.images().get().await?;
    if images.len() as u64 >= MAX_IMAGES {
        invalid!(image => format!("Un producto admite hasta {MAX_IMAGES} imágenes."));
    }

    if let Some(variant_id) = input.variant_id {
        let belongs = ProductVariant::query()
            .filter(ProductVariant::id.eq(variant_id) & ProductVariant::product_id.eq(product.id))
            .exists()
            .await?;

        if !belongs {
            invalid!(variant_id => "Elige una variante de este producto.");
        }
    }

    let directory = format!("tenants/{}/products/{}", product.tenant_id, product.id);
    let path = input.image.store(&directory).disk(DISK).await?;
    let sort_order = images.iter().map(|image| image.sort_order + 1).max().unwrap_or(0);

    let image = create!(ProductImage {
        tenant_id: product.tenant_id,
        product_id: product.id,
        variant_id: input.variant_id,
        image_path: path,
        sort_order,
        is_primary: images.is_empty(),
    })
    .await?;

    Ok((StatusCode::CREATED, Json(ImageResource::from_model(&image).await?)))
}

pub async fn update(
    tenancy: Tenancy,
    mut product_image: ProductImage,
    Valid(input): Valid<ImageChanges>,
) -> laravel::Result<Json<ImageResource>> {
    tenancy.ensure_owns(product_image.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;

    if input.is_primary.present() == Some(&true) {
        ProductImage::query()
            .filter(ProductImage::product_id.eq(product_image.product_id))
            .update()
            .is_primary(false)
            .await?;
        update!(product_image { is_primary: true }).await?;
    }

    if let Some(sort_order) = input.sort_order.present() {
        update!(product_image {
            sort_order: *sort_order
        })
        .await?;
    }

    Ok(Json(ImageResource::from_model(&product_image).await?))
}

pub async fn destroy(tenancy: Tenancy, product_image: ProductImage) -> laravel::Result<StatusCode> {
    tenancy.ensure_owns(product_image.tenant_id)?;
    tenancy.authorize(Permission::ManageCatalog)?;

    let product_id = product_image.product_id;
    let was_primary = product_image.is_primary;
    let path = product_image.image_path.clone();

    product_image.delete().await?;
    storage::disk(DISK)?.delete(&path).await?;

    if was_primary {
        let next = ProductImage::query()
            .filter(ProductImage::product_id.eq(product_id))
            .order_by(ProductImage::sort_order)
            .order_by(ProductImage::id)
            .first()
            .await?;

        if let Some(mut next) = next {
            update!(next { is_primary: true }).await?;
        }
    }

    Ok(StatusCode::NO_CONTENT)
}
