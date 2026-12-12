use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenants", |table| {
            table.id();
            table.string("name");
            table.string("slug").length(100).unique();
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await
}
