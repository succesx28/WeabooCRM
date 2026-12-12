use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("leads", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table
                .foreign_id("customer_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("title").length(160);
            table.string("contact_name").length(160);
            table.string("company_name").length(200).nullable();
            table.string("document_type").length(10).nullable();
            table.string("document_number").length(20).nullable();
            table.string("email").length(160).nullable();
            table.string("phone").length(20).nullable();
            table.string("source").length(30);
            table.string("status").length(20);
            table.decimal("estimated_value", 12, 2).nullable();
            table
                .foreign_id("assigned_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.date("next_follow_up_on").nullable();
            table.text("notes").nullable();
            table.timestamp("converted_at").nullable();
            table.timestamps();

            table.index(["tenant_id", "status"]);
            table.index(["tenant_id", "assigned_user_id"]);
            table.index(["tenant_id", "next_follow_up_on"]);
        })
        .await
}
