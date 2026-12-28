use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;
use crate::support::owner::{LOCAL_OWNER_EMAIL, LOCAL_OWNER_NAME};

#[seeder(without_events)]
pub async fn local_owner() -> laravel::Result<()> {
    User::first_or_create(
        User::email.eq(LOCAL_OWNER_EMAIL),
        create!(User::factory() {
            name: LOCAL_OWNER_NAME,
            email: LOCAL_OWNER_EMAIL,
        }),
    )
    .await?;

    Ok(())
}

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    local_owner().await?;

    Ok(())
}
