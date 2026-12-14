use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("company_settings", |table| {
            // Nubefact's RUTA, and its TOKEN encrypted with the application key.
            table.string("provider_url").length(300).nullable();
            table.text("provider_token").nullable();
        })
        .await?;

    tx.schema()
        .alter("sales_documents", |table| {
            table.string("provider_message").length(1000).nullable();
            table.string("provider_link").length(300).nullable();
            table.timestamp("submitted_at").nullable();
            table.index(["sunat_status", "created_at"]);
        })
        .await
}
