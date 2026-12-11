use app::models::User;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

// Spanish names and WhatsApp messages need 4-byte UTF-8, which MySQL only keeps with utf8mb4.
#[laravel::test]
async fn the_database_keeps_spanish_text_and_emoji(_app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { name: "Ñandú Pérez 🛒" }).await?;

    assert_eq!(User::find_or_fail(user.id).await?.name, "Ñandú Pérez 🛒");

    let charset = db::query!("SELECT @@character_set_database").scalar::<String>().await?;
    assert_eq!(charset.as_deref(), Some("utf8mb4"));

    Ok(())
}
