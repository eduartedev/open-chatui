use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("attachments", |table| {
            table.id();
            table.foreign_id("message_id").constrained().cascade_on_delete();
            table.foreign_id("chat_id").constrained().cascade_on_delete();
            table.string("original_name");
            table.string("storage_path");
            table.string("kind");
            table.string("mime");
            table.big_integer("byte_size");
            table.text("extracted_text").nullable();
            table.boolean("sent_to_model").default(false);
            table.timestamps();

            table.index(["message_id"]);
            table.index(["chat_id"]);
        })
        .await
}
