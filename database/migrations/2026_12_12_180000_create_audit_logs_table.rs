use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("action").length(40);
            table.string("entity_type").length(30);
            table.big_integer("entity_id").unsigned();
            table.json("metadata_json").nullable();
            table.string("ip_address").length(45).nullable();
            table.timestamps();

            table.index(["tenant_id", "id"]);
            table.index(["tenant_id", "entity_type", "entity_id"]);
        })
        .await
}
