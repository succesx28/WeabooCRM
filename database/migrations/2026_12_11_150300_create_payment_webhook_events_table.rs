use laravel::db::Transaction;

/// Global on purpose: the provider posts before we know which store an event belongs to.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payment_webhook_events", |table| {
            table.id();
            table.string("provider").length(20);
            table.string("provider_event_id").length(80).nullable();
            table.string("event_type").length(80);
            table.json("payload_json");
            table.string("processing_status").length(20);
            table.string("processing_note").length(300).nullable();
            table.timestamp("processed_at").nullable();
            table.timestamps();

            table.unique(["provider", "provider_event_id"]);
        })
        .await
}
