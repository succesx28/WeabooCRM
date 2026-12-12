use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("phone").length(30).nullable();
            table.boolean("is_active").default(true);
            table.boolean("is_platform_admin").default(false);
        })
        .await
}
