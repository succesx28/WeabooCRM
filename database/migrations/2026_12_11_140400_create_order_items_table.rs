use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_items", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.foreign_id("product_id").constrained().restrict_on_delete();
            table
                .foreign_id("variant_id")
                .nullable()
                .references("product_variants")
                .null_on_delete();
            table.string("product_name_snapshot").length(180);
            table.string("variant_name_snapshot").length(120);
            table.string("sku_snapshot").length(60).nullable();
            table.integer("quantity");
            table.decimal("unit_price", 10, 2);
            table.decimal("discount_amount", 10, 2);
            table.decimal("tax_amount", 10, 2);
            table.decimal("line_total", 10, 2);
            table.timestamps();
        })
        .await
}
