use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("inventory_movements", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table
                .foreign_id("variant_id")
                .references("product_variants")
                .cascade_on_delete();
            table.string("movement_type").length(20);
            table.integer("quantity");
            table.integer("stock_after");
            table.string("reference_type").length(60).nullable();
            table.big_integer("reference_id").unsigned().nullable();
            table.string("notes").length(500).nullable();
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["variant_id", "id"]);
        })
        .await
}
