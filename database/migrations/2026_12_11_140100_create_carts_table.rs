use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("carts", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table
                .foreign_id("customer_id")
                .nullable()
                .references("customers")
                .null_on_delete();
            table.string("session_token_hash").length(64).unique();
            table.string("status").length(20);
            table.timestamp("expires_at");
            table.timestamps();
        })
        .await
}
