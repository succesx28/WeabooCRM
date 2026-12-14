use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sales_documents", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.foreign_id("order_id").constrained().restrict_on_delete();
            table.foreign_id("customer_id").constrained().restrict_on_delete();
            table.string("document_type").length(30);
            table.string("series").length(4);
            table.integer("correlative").unsigned();
            table.string("full_number").length(20);
            table.date("issue_date");
            table.string("currency").length(3);
            table.decimal("subtotal", 12, 2);
            table.decimal("tax_total", 12, 2);
            table.decimal("total", 12, 2);
            // Issuer, receiver and lines exactly as printed, so the document never changes afterwards.
            table.json("snapshot_json");
            // Only for documents sent to SUNAT through the provider.
            table.string("sunat_status").length(30).nullable();
            table.string("provider_status").length(60).nullable();
            table.string("xml_path").length(300).nullable();
            table.string("pdf_path").length(300).nullable();
            table.string("cdr_path").length(300).nullable();
            table.json("provider_response_json").nullable();
            table.foreign_id("created_by").nullable().references("users").null_on_delete();
            table.timestamp("voided_at").nullable();
            table.foreign_id("voided_by").nullable().references("users").null_on_delete();
            table.string("void_reason").length(300).nullable();
            table.timestamps();

            table
                .unique(["tenant_id", "document_type", "series", "correlative"])
                .name("sales_documents_number_unique");
            table.index(["tenant_id", "order_id"]);
        })
        .await
}
