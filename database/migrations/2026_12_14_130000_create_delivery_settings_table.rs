use laravel::db::Transaction;

/// How each store delivers: which days customers may pick, how many orders fit a time window, and
/// what shipping costs.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("delivery_settings", |table| {
            table.id();
            table.foreign_id("tenant_id").unique().constrained().cascade_on_delete();
            table.integer("min_days_ahead").default(1);
            table.integer("max_days_ahead").default(14);
            // ISO weekdays without deliveries: 1 is Monday, 7 is Sunday.
            table.json("closed_weekdays").default("[]");
            table.integer("slot_capacity").nullable();
            table.decimal("shipping_cost", 10, 2).default(0);
            table.decimal("free_shipping_from", 10, 2).nullable();
            table.timestamps();
        })
        .await
}
