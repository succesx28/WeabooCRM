use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sales_opportunities", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("customer_id").constrained().restrict_on_delete();
            table.foreign_id("lead_id").nullable().constrained().null_on_delete();
            table.string("title").length(160);
            table.string("stage").length(20);
            table.decimal("estimated_amount", 12, 2);
            table.date("expected_close_date").nullable();
            table
                .foreign_id("assigned_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.text("notes").nullable();
            table.timestamp("closed_at").nullable();
            table.timestamps();

            table.index(["tenant_id", "stage"]);
            table.index(["tenant_id", "assigned_user_id"]);
            table.index(["customer_id"]);
        })
        .await
}
