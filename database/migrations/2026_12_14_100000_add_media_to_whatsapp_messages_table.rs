use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("whatsapp_messages", |table| {
            // Meta's id for a photo, audio, video, document or sticker; the file is fetched later.
            table.string("media_id").length(128).nullable();
            table.string("media_mime_type").length(100).nullable();
            table.string("media_filename").length(255).nullable();
            table.string("media_status").length(20).nullable();
            table.string("media_path").length(255).nullable();
            table.integer("media_attempts").default(0);
            table.string("media_error").length(300).nullable();
            table.index(["media_status", "id"]);
        })
        .await
}
