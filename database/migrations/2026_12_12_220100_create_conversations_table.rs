use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("conversations", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("whatsapp_account_id").constrained().cascade_on_delete();
            table.string("contact_wa_id").length(32);
            table.string("contact_name").length(160).nullable();
            table.foreign_id("customer_id").nullable().constrained().null_on_delete();
            table.foreign_id("order_id").nullable().constrained().null_on_delete();
            table
                .foreign_id("opportunity_id")
                .nullable()
                .references("sales_opportunities")
                .null_on_delete();
            table.string("status").length(20);
            table
                .foreign_id("assigned_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.integer("unread_count").default(0);
            table.string("last_message_preview").length(200).nullable();
            table.timestamp("last_message_at").nullable();
            table.timestamp("last_inbound_at").nullable();
            table.timestamps();

            table.unique(["whatsapp_account_id", "contact_wa_id"]);
            table.index(["tenant_id", "status", "last_message_at"]);
            table.index(["tenant_id", "assigned_user_id"]);
            table.index(["tenant_id", "customer_id"]);
        })
        .await
}
