use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("providers", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("driver");
            table.string("base_url");
            table.text("api_key");
            table.json("models").default("[]");
            table.boolean("enabled").default(true);
            table.timestamps();

            table.index(["user_id", "enabled"]);
        })
        .await
}
