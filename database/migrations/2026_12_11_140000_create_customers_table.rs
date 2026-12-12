use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customers", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.string("document_type").length(10);
            table.string("document_number").length(20);
            table.string("first_name").length(80).nullable();
            table.string("last_name").length(80).nullable();
            table.string("business_name").length(200).nullable();
            table.string("email").length(160).nullable();
            table.string("phone").length(20).nullable();
            table.string("whatsapp_phone").length(20).nullable();
            table.text("notes").nullable();
            table.string("source").length(30);
            table
                .foreign_id("assigned_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.unique(["tenant_id", "document_type", "document_number"]);
        })
        .await
}
