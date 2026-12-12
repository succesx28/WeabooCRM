use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.timestamp("reservation_expires_at").nullable();

            table.index(["status", "reservation_expires_at"]);
        })
        .await
}
