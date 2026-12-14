mod support;

use app::models::{Customer, Membership, Role, Task, TaskStatus, Tenant, User};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use support::{member_of, place_order, product_in};

async fn create_task(app: &Application, user: &User, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/panel/api/tasks").acting_as(user).json(body).await;
    response.assert_created();
    response.json()
}

#[laravel::test]
async fn people_see_the_tasks_they_created_or_were_given(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let beto = member_of(&tenant, Role::Seller).await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    let own = create_task(&app, &ana, json!({ "title": "Llamar a Rosa" })).await;
    assert_eq!(own["assignee"]["id"], ana.id);
    assert_eq!(own["status"], "todo");
    assert_eq!(own["priority"], "medium");
    let own_url = format!("/panel/api/tasks/{}", own["id"]);

    app.get("/panel/api/tasks")
        .acting_as(&beto)
        .await
        .assert_json_path("total", 0);
    app.get(&own_url).acting_as(&beto).await.assert_not_found();
    app.post(format!("{own_url}/comments"))
        .acting_as(&beto)
        .json(json!({ "comment": "hola" }))
        .await
        .assert_not_found();
    app.get(format!("/panel/tareas/{}", own["id"]))
        .acting_as(&beto)
        .await
        .assert_not_found();

    // A seller only creates tasks for themselves.
    app.post("/panel/api/tasks")
        .acting_as(&ana)
        .json(json!({ "title": "Para Beto", "assigned_to": beto.id }))
        .await
        .assert_invalid(&["assigned_to"]);

    // An admin gives Beto a task: Beto moves it and comments, but doesn't rewrite, reassign or delete it.
    let given = create_task(
        &app,
        &admin,
        json!({ "title": "Preparar cotización", "assigned_to": beto.id, "priority": "urgent" }),
    )
    .await;
    let given_url = format!("/panel/api/tasks/{}", given["id"]);
    app.get("/panel/api/tasks")
        .acting_as(&beto)
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.can_edit", false);
    app.patch(&given_url)
        .acting_as(&beto)
        .json(json!({ "status": "in_progress" }))
        .await
        .assert_ok()
        .assert_json_path("status", "in_progress");
    app.post(format!("{given_url}/comments"))
        .acting_as(&beto)
        .json(json!({ "comment": "Esperando precios del proveedor." }))
        .await
        .assert_created();
    app.patch(&given_url)
        .acting_as(&beto)
        .json(json!({ "title": "Otra cosa" }))
        .await
        .assert_forbidden();
    app.patch(&given_url)
        .acting_as(&beto)
        .json(json!({ "assigned_to": ana.id }))
        .await
        .assert_invalid(&["assigned_to"]);
    app.delete(&given_url).acting_as(&beto).await.assert_forbidden();

    app.get("/panel/api/tasks")
        .acting_as(&admin)
        .await
        .assert_json_path("total", 2);
    app.get("/panel/api/tasks?scope=created_by_me")
        .acting_as(&admin)
        .await
        .assert_json_path("total", 1);

    // The creator may delete their own task.
    app.delete(&own_url).acting_as(&ana).await.assert_no_content();
    assert_eq!(Task::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn changes_are_kept_in_the_history(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let beto = member_of(&tenant, Role::Seller).await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let task = create_task(&app, &admin, json!({ "title": "Revisar stock", "assigned_to": ana.id })).await;
    let url = format!("/panel/api/tasks/{}", task["id"]);

    let done = app.patch(&url).acting_as(&ana).json(json!({ "status": "done" })).await;
    done.assert_ok();
    assert!(done.json()["completed_at"].is_string());

    let reopened = app
        .patch(&url)
        .acting_as(&ana)
        .json(json!({ "status": "in_progress" }))
        .await;
    assert!(reopened.json()["completed_at"].is_null());

    app.patch(&url)
        .acting_as(&admin)
        .json(json!({ "assigned_to": beto.id, "priority": "high", "title": "Revisar stock de figuras" }))
        .await
        .assert_ok()
        .assert_json_path("assignee.id", beto.id)
        .assert_json_path("priority", "high");

    // Ana no longer works it, and didn't create it.
    app.get(&url).acting_as(&ana).await.assert_not_found();

    app.get(format!("{url}/history"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("0.action", "edited")
        .assert_json_path("1.action", "priority_changed")
        .assert_json_path("2.action", "reassigned")
        .assert_json_path("2.details.from", ana.name.clone())
        .assert_json_path("2.details.to", beto.name.clone())
        .assert_json_path("3.action", "status_changed")
        .assert_json_path("3.details.to", "in_progress")
        .assert_json_path("4.details.to", "done")
        .assert_json_path("5.action", "created");

    Ok(())
}

#[laravel::test]
async fn overdue_tasks_are_counted_and_filtered(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let yesterday = (laravel::now().timestamp() - 24.hours()).to_string();
    let next_week = (laravel::now().timestamp() + (5 * 24).hours()).to_string();

    let late = create_task(&app, &ana, json!({ "title": "Atrasada", "due_at": yesterday })).await;
    create_task(&app, &ana, json!({ "title": "Próxima", "due_at": next_week })).await;
    create_task(&app, &ana, json!({ "title": "Sin fecha" })).await;
    let finished = create_task(&app, &ana, json!({ "title": "Hecha", "due_at": yesterday })).await;
    app.patch(format!("/panel/api/tasks/{}", finished["id"]))
        .acting_as(&ana)
        .json(json!({ "status": "done" }))
        .await
        .assert_ok();

    app.get("/panel/api/tasks?due=overdue")
        .acting_as(&ana)
        .await
        .assert_json_path("total", 1)
        .assert_json_path("data.0.id", late["id"].clone())
        .assert_json_path("data.0.is_overdue", true);
    app.get("/panel/api/tasks?due=without_date")
        .acting_as(&ana)
        .await
        .assert_json_path("total", 1);
    app.get("/panel/api/tasks?due=next_seven_days")
        .acting_as(&ana)
        .await
        .assert_json_path("total", 1);
    app.get("/panel/api/tasks?status=done")
        .acting_as(&ana)
        .await
        .assert_json_path("total", 1);

    // Dated tasks come first, soonest first.
    app.get("/panel/api/tasks?status=todo")
        .acting_as(&ana)
        .await
        .assert_json_path("data.0.title", "Atrasada")
        .assert_json_path("data.1.title", "Próxima")
        .assert_json_path("data.2.title", "Sin fecha");

    app.get("/panel/api/tasks/stats")
        .acting_as(&ana)
        .await
        .assert_ok()
        .assert_json_path("open", 3)
        .assert_json_path("overdue", 1)
        .assert_json_path("done_this_week", 1)
        .assert_json_path("workload", serde_json::Value::Null);

    let stats = app.get("/panel/api/tasks/stats").acting_as(&admin).await.json();
    let ana_load = stats["workload"]
        .as_array()
        .unwrap()
        .iter()
        .find(|member| member["user"]["id"] == ana.id)
        .cloned()
        .unwrap();
    assert_eq!(ana_load["open"], 3);
    assert_eq!(ana_load["overdue"], 1);

    Ok(())
}

#[laravel::test]
async fn tasks_link_only_to_records_their_creator_can_see(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let ana = member_of(&tenant, Role::Seller).await?;
    let beto = member_of(&tenant, Role::Seller).await?;
    let driver = member_of(&tenant, Role::DeliveryOperator).await?;
    let mine = Customer::factory()
        .for_(Customer::tenant, &tenant)
        .state({
            let id = ana.id;
            move |customer, _| customer.assigned_user_id(Some(id))
        })
        .create()
        .await?;
    let foreign = Customer::factory().for_(Customer::tenant, &other).create().await?;
    let (_, variant) = product_in(&tenant, "Polo", "40", 5).await?;
    let (_, placed) = place_order(&app, &tenant, &variant, 1, "40").await;

    let linked = create_task(
        &app,
        &ana,
        json!({ "title": "Llamar", "related_type": "customer", "related_id": mine.id }),
    )
    .await;
    assert_eq!(linked["related"]["label"], mine.display_name());

    app.get(format!("/panel/api/tasks?related_type=customer&related_id={}", mine.id))
        .acting_as(&ana)
        .await
        .assert_json_path("total", 1);

    for (user, kind, id) in [
        (&beto, "customer", mine.id),
        (&ana, "customer", foreign.id),
        (&driver, "order", placed["id"].as_u64().unwrap()),
    ] {
        app.post("/panel/api/tasks")
            .acting_as(user)
            .json(json!({ "title": "X", "related_type": kind, "related_id": id }))
            .await
            .assert_invalid(&["related_id"]);
    }

    create_task(
        &app,
        &beto,
        json!({ "title": "Despachar", "related_type": "order", "related_id": placed["id"] }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn tasks_go_only_to_active_members_of_the_store(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let outsider = member_of(&other, Role::Seller).await?;
    let leaving = member_of(&tenant, Role::Seller).await?;
    let mut membership = Membership::query()
        .filter(Membership::user_id.eq(leaving.id))
        .first()
        .await?
        .unwrap();
    update!(membership { is_active: false }).await?;
    let foreign_task = create_task(&app, &outsider, json!({ "title": "Ajena" })).await;

    for user_id in [outsider.id, leaving.id] {
        app.post("/panel/api/tasks")
            .acting_as(&admin)
            .json(json!({ "title": "X", "assigned_to": user_id }))
            .await
            .assert_invalid(&["assigned_to"]);
    }

    app.get(format!("/panel/api/tasks/{}", foreign_task["id"]))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get("/panel/api/tasks")
        .acting_as(&admin)
        .await
        .assert_json_path("total", 0);
    assert_eq!(
        Task::query().filter(Task::status.eq(TaskStatus::Todo)).count().await?,
        1
    );

    Ok(())
}
