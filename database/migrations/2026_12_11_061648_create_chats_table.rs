use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("chats", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("provider_id").constrained().cascade_on_delete();
            table.string("model");
            table.string("title");
            table.timestamps();

            table.index(["user_id", "updated_at"]);
        })
        .await
}
