use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("products", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table
                .foreign_id("category_id")
                .nullable()
                .references("categories")
                .null_on_delete();
            table.string("name").length(180);
            table.string("slug").length(200);
            table.text("description").nullable();
            table.decimal("base_price", 10, 2);
            table.string("sku").length(60).nullable();
            table.boolean("is_active").default(true);
            table.boolean("is_featured").default(false);
            table.timestamps();

            table.unique(["tenant_id", "slug"]);
            table.unique(["tenant_id", "sku"]);
            table.index(["tenant_id", "is_active"]);
            table.check("products_base_price_check", col("base_price").ge(0));
        })
        .await
}
