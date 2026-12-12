use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.integer("sequence").unsigned();
            table.string("order_number").length(20);
            table.string("tracking_code_hash").length(64).unique();
            table.foreign_id("customer_id").constrained().restrict_on_delete();
            table
                .foreign_id("seller_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("status").length(30);
            table.string("payment_status").length(30);
            table.string("receipt_type").length(10);
            table.string("billing_document_type").length(10);
            table.string("billing_document_number").length(20);
            table.string("billing_name").length(200);
            table.string("contact_email").length(160);
            table.string("contact_phone").length(20);
            table.decimal("subtotal", 10, 2);
            table.decimal("discount_total", 10, 2);
            table.decimal("tax_total", 10, 2);
            table.decimal("shipping_total", 10, 2);
            table.decimal("grand_total", 10, 2);
            table.string("currency").length(3);
            table.string("customer_notes").length(500).nullable();
            table.timestamps();

            table.unique(["tenant_id", "sequence"]);
            table.unique(["tenant_id", "order_number"]);
            table.index(["tenant_id", "status"]);
        })
        .await
}
