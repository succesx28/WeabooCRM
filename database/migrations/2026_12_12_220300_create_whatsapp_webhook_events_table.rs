use laravel::db::Transaction;

/// Global on purpose, like the payment events: the notification names the store only inside.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("whatsapp_webhook_events", |table| {
            table.id();
            // Meta sends no event id; a retry repeats the same body.
            table.string("payload_hash").length(64).unique();
            table.json("payload_json");
            table.string("processing_status").length(20);
            table.string("processing_note").length(300).nullable();
            table.timestamp("processed_at").nullable();
            table.timestamps();
        })
        .await
}
