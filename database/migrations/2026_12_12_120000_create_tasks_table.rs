use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tasks", |table| {
            table.id();
            table.foreign_id("tenant_id").constrained().cascade_on_delete();
            table.string("title").length(200);
            table.text("description").nullable();
            table.string("status").length(20);
            table.string("priority").length(20);
            table.foreign_id("assigned_to").references("users").cascade_on_delete();
            table
                .foreign_id("created_by")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamp("due_at").nullable();
            table.timestamp("completed_at").nullable();
            // What the task is about: a customer, lead, opportunity or order of the same tenant.
            table.string("related_type").length(20).nullable();
            table.big_integer("related_id").unsigned().nullable();
            table.timestamps();

            table.index(["tenant_id", "status"]);
            table.index(["tenant_id", "assigned_to", "status"]);
            table.index(["tenant_id", "due_at"]);
            table.index(["related_type", "related_id"]);
        })
        .await
}
