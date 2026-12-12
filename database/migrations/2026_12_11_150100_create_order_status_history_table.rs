use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_status_history", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.string("old_status").length(30).nullable();
            table.string("new_status").length(30);
            table.string("comment").length(500).nullable();
            table
                .foreign_id("changed_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["order_id", "id"]);
        })
        .await
}
