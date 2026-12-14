use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("document_series", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.string("document_type").length(30);
            table.string("series").length(4);
            // Taken under a row lock when a document is issued, so numbers never repeat or skip.
            table.integer("next_correlative").unsigned();
            table.boolean("is_active").default(true);
            table.timestamps();

            table
                .unique(["tenant_id", "document_type", "series"])
                .name("document_series_tenant_type_series_unique");
        })
        .await
}
