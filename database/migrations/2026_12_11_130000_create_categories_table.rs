use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.string("name").length(120);
            table.string("slug").length(140);
            table.text("description").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();

            table.unique(["tenant_id", "slug"]);
        })
        .await
}
