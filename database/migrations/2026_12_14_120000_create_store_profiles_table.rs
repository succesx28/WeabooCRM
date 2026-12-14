use laravel::db::Transaction;

/// What the online store shows its visitors about the business: how to reach it and its policies.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("store_profiles", |table| {
            table.id();
            table.foreign_id("tenant_id").unique().constrained().cascade_on_delete();
            table.string("contact_phone").length(20).nullable();
            table.string("contact_email").length(160).nullable();
            table.string("whatsapp_phone").length(20).nullable();
            table.string("address").length(300).nullable();
            table.string("opening_hours").length(200).nullable();
            table.text("privacy_policy").nullable();
            table.text("terms").nullable();
            table.timestamps();
        })
        .await
}
