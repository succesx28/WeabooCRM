use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_images", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table
                .foreign_id("variant_id")
                .nullable()
                .references("product_variants")
                .null_on_delete();
            table.string("image_path");
            table.integer("sort_order").default(0);
            table.boolean("is_primary").default(false);
            table.timestamps();

            table.index(["product_id", "sort_order"]);
        })
        .await
}
