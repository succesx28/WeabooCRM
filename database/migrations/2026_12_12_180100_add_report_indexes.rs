use laravel::db::Transaction;

/// Indexes for the reports and dashboard cards, which read a tenant's rows by creation date.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.index(["tenant_id", "payment_status", "created_at"]);
            table.index(["tenant_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .alter("customers", |table| {
            table.index(["tenant_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .alter("leads", |table| {
            table.index(["tenant_id", "created_at"]);
        })
        .await
}
