use laravel::db::Transaction;

/// The store's tax identity, copied onto every document it issues.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("company_settings", |table| {
            table.id();
            table.foreign_id("tenant_id").unique().constrained().cascade_on_delete();
            table.string("legal_name").length(200);
            table.string("trade_name").length(200).nullable();
            table.string("ruc").length(11);
            table.string("fiscal_address").length(300);
            table.string("ubigeo").length(6).nullable();
            table.string("tax_regime").length(20).nullable();
            table.decimal("igv_rate", 5, 2);
            // Unset until the business picks an electronic invoicing provider.
            table.string("invoice_provider").length(30).nullable();
            table.timestamps();
        })
        .await
}
