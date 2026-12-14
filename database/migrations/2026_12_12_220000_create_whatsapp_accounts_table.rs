use laravel::db::Transaction;

/// A store's WhatsApp Business number. `phone_number_id` is how Meta's webhooks name it, so it
/// routes every notification to its store.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("whatsapp_accounts", |table| {
            table.id();
            table.foreign_id("tenant_id").unique().constrained().cascade_on_delete();
            table.string("phone_number_id").length(40).unique();
            table.string("business_account_id").length(40).nullable();
            table.string("display_phone_number").length(30).nullable();
            // Encrypted with the application key.
            table.text("access_token");
            table.boolean("is_active").default(true);
            table.timestamps();
        })
        .await
}
