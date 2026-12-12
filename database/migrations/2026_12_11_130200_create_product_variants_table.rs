use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_variants", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().cascade_on_delete();
            table.string("name").length(120);
            table.string("sku").length(60).nullable();
            table.decimal("price", 10, 2).nullable();
            table.integer("stock_quantity").default(0);
            table.json("attributes");
            table.boolean("is_active").default(true);
            table.timestamps();

            table.unique(["tenant_id", "sku"]);
            table.check("product_variants_price_check", col("price").ge(0));
            table.check("product_variants_stock_check", col("stock_quantity").ge(0));
        })
        .await
}
