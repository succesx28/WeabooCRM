use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("deliveries", |table| {
            table.id();
            table.foreign_id("order_id").constrained().cascade_on_delete();
            table.date("delivery_date");
            table.string("delivery_time_start").length(5);
            table.string("delivery_time_end").length(5);
            table.string("recipient_name").length(160);
            table.string("recipient_phone").length(20);
            table.string("address_text").length(255);
            table.string("reference").length(255).nullable();
            table.string("district").length(80);
            table.string("province").length(80);
            table.string("department").length(80);
            table.decimal("latitude", 10, 7).nullable();
            table.decimal("longitude", 10, 7).nullable();
            table.string("google_maps_url").length(500).nullable();
            table.string("delivery_status").length(30);
            table.string("delivery_notes").length(500).nullable();
            table
                .foreign_id("assigned_operator_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["delivery_date"]);
        })
        .await
}
