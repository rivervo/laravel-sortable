use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dummies", |table| {
            table.increments("id");
            table.string("name");
            table.string("custom_column_sort");
            table.integer("order_column");
            table.integer("list_id").nullable();
            table.timestamp("updated_at").nullable();
        })
        .await
}
