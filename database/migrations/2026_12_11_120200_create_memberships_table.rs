use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("memberships", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(30);
            table.boolean("is_active").default(true);
            table.timestamps();

            table.unique(["tenant_id", "user_id"]);
            table.index(["user_id", "is_active"]);
        })
        .await
}
