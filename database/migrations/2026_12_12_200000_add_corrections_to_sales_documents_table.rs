use laravel::db::Transaction;

/// Corrections of documents SUNAT already accepted: a low notice (comunicación de baja) sent
/// through the provider, or a credit note that points at the document it corrects.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sales_documents", |table| {
            table
                .foreign_id("related_document_id")
                .nullable()
                .references("sales_documents")
                .null_on_delete();
            table.string("void_status").length(20).nullable();
            table.string("void_message").length(1000).nullable();
            table.timestamp("void_requested_at").nullable();

            table.index(["void_status", "void_requested_at"]);
        })
        .await
}
