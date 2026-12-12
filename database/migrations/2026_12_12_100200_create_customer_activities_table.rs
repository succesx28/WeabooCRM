use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customer_activities", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            // An activity belongs to a lead, a customer, or both once the lead is converted.
            table.foreign_id("customer_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("lead_id").nullable().constrained().cascade_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("activity_type").length(20);
            table.string("description").length(1000);
            table.timestamp("occurred_at");
            table.timestamps();

            table.index(["customer_id", "occurred_at"]);
            table.index(["lead_id", "occurred_at"]);
        })
        .await
}
