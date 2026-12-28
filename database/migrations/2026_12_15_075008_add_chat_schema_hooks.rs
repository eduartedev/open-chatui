use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("providers", |table| {
            table
                .json("capabilities")
                .default(r#"{"streaming":true,"tools":false,"vision":false}"#);
        })
        .await?;

    tx.schema()
        .alter("chats", |table| {
            table.json("settings").default("{}");
        })
        .await?;

    tx.schema()
        .alter("messages", |table| {
            table.string("status").default("complete");
            table.text("error").nullable();
            table.json("meta").default("{}");
        })
        .await?;

    Ok(())
}
