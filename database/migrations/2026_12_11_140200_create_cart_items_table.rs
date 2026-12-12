use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_items", |table| {
            table.id();
            table.foreign_id("cart_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table
                .foreign_id("variant_id")
                .references("product_variants")
                .cascade_on_delete();
            table.integer("quantity");
            table.decimal("unit_price_snapshot", 10, 2);
            table.timestamps();

            table.unique(["cart_id", "variant_id"]);
            table.check("cart_items_quantity_check", col("quantity").gt(0));
        })
        .await
}
