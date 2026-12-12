use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payments", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.string("provider").length(20);
            table.string("provider_payment_id").length(60).nullable().unique();
            table.string("provider_order_id").length(60).nullable();
            table.string("payment_method").length(20);
            table.decimal("amount", 10, 2);
            table.string("currency").length(3);
            table.string("status").length(30);
            table.string("failure_message").length(300).nullable();
            table.timestamp("paid_at").nullable();
            table.json("raw_response_json").nullable();
            table.timestamps();

            table.index(["order_id", "id"]);
        })
        .await
}
