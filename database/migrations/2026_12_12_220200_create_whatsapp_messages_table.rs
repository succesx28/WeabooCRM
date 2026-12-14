use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("whatsapp_messages", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("conversation_id").constrained().cascade_on_delete();
            // Meta's `wamid`: the same message delivered twice is stored once.
            table.string("provider_message_id").length(160).nullable().unique();
            table.string("direction").length(10);
            table.string("message_type").length(20);
            table.text("body").nullable();
            table.string("delivery_status").length(20);
            table.string("error_message").length(500).nullable();
            table
                .foreign_id("author_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("provider_timestamp").nullable();
            table.timestamps();

            table.index(["conversation_id", "id"]);
        })
        .await
}
