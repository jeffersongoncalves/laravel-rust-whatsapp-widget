use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("whatsapp_agents", |table| {
            table.id();
            table.boolean("active");
            table.string("name");
            table.string("phone");
            table.string("text").nullable();
            table.string("image").nullable();
            table.timestamp("created_at");
            table.timestamp("updated_at");
        })
        .await
}
