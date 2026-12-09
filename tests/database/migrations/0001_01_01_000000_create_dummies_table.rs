use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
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
