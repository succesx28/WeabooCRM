mod support;

use app::models::{AuditAction, AuditLog, Order, OrderStatus, PaymentStatus, Role, Tenant};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{member_of, place_order, product_in};

fn amount(value: &serde_json::Value) -> f64 {
    value.as_str().expect("a decimal string").parse().expect("a decimal")
}

async fn mark_paid(order_id: u64) -> laravel::Result<Order> {
    let mut order = Order::find_or_fail(order_id).await?;
    update!(order {
        status: OrderStatus::Paid,
        payment_status: PaymentStatus::Paid,
    })
    .await?;

    Ok(order)
}

#[laravel::test]
async fn reports_count_only_collected_sales_of_the_tenant(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (_, figure) = product_in(&tenant, "Figura Goku", "120", 10).await?;
    let (_, poster) = product_in(&tenant, "Póster Naruto", "30", 10).await?;

    let (_, first) = place_order(&app, &tenant, &figure, 1, "120").await;
    let (_, second) = place_order(&app, &tenant, &figure, 2, "240").await;
    let (_, third) = place_order(&app, &tenant, &poster, 1, "30").await;
    let (_, unpaid) = place_order(&app, &tenant, &poster, 3, "90").await;
    for placed in [&first, &second, &third] {
        mark_paid(placed["id"].as_u64().unwrap()).await?;
    }

    let other = Tenant::factory().create().await?;
    let (_, foreign) = product_in(&other, "Figura ajena", "999", 5).await?;
    let (_, foreign_order) = place_order(&app, &other, &foreign, 1, "999").await;
    mark_paid(foreign_order["id"].as_u64().unwrap()).await?;

    let summary = app.get("/panel/api/reports/sales-summary").acting_as(&admin).await;
    summary.assert_ok();
    let summary = summary.json();
    assert_eq!(summary["orders"], 4);
    assert_eq!(summary["paid_orders"], 3);
    assert_eq!(amount(&summary["revenue"]), 390.0);
    assert_eq!(amount(&summary["average_ticket"]), 130.0);
    assert_eq!(summary["new_customers"], 1);
    let pending = summary["by_status"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["status"] == "pending_payment")
        .expect("the unpaid order");
    assert_eq!(pending["count"], 1);
    assert!(unpaid["id"].is_u64());

    let products = app
        .get("/panel/api/reports/top-products")
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(products[0]["product_name"], "Figura Goku");
    assert_eq!(amount(&products[0]["units"]), 3.0);
    assert_eq!(amount(&products[0]["revenue"]), 360.0);
    assert_eq!(products[1]["product_name"], "Póster Naruto");
    assert_eq!(products.as_array().unwrap().len(), 2);

    let customers = app
        .get("/panel/api/reports/top-customers")
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(customers.as_array().unwrap().len(), 1);
    assert_eq!(customers[0]["orders"], 3);
    assert_eq!(amount(&customers[0]["revenue"]), 390.0);

    let widget = app.get("/panel/api/dashboard/sales").acting_as(&admin).await;
    widget.assert_ok();
    assert_eq!(widget.json()["today_orders"], 3);
    assert_eq!(amount(&widget.json()["month_revenue"]), 390.0);

    Ok(())
}

#[laravel::test]
async fn daily_sales_follow_the_lima_calendar(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let (_, figure) = product_in(&tenant, "Figura Goku", "120", 10).await?;

    // 04:30 UTC on 10 March is still 23:30 on 9 March in Lima.
    let (_, late) = place_order(&app, &tenant, &figure, 1, "120").await;
    let mut late = mark_paid(late["id"].as_u64().unwrap()).await?;
    let late_evening: Timestamp = "2026-03-10T04:30:00Z".parse().unwrap();
    update!(late {
        created_at: late_evening
    })
    .await?;

    let days = app
        .get("/panel/api/reports/daily-sales?from=2026-03-08&to=2026-03-10")
        .acting_as(&admin)
        .await;
    days.assert_ok();
    let days = days.json();
    let days = days.as_array().unwrap();
    assert_eq!(days.len(), 3);
    assert_eq!(days[0]["day"], "2026-03-08");
    assert_eq!(days[0]["orders"], 0);
    assert_eq!(days[1]["day"], "2026-03-09");
    assert_eq!(days[1]["orders"], 1);
    assert_eq!(amount(&days[1]["revenue"]), 120.0);
    assert_eq!(days[2]["orders"], 0);

    Ok(())
}

#[laravel::test]
async fn reports_are_for_admins_and_bounded(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;

    for url in [
        "/panel/reportes",
        "/panel/auditoria",
        "/panel/api/reports/sales-summary",
        "/panel/api/reports/daily-sales",
        "/panel/api/reports/top-products",
        "/panel/api/reports/top-customers",
        "/panel/api/dashboard/sales",
        "/panel/api/audit-logs",
    ] {
        app.get(url).acting_as(&seller).await.assert_forbidden();
    }

    app.get("/panel/api/reports/daily-sales?from=2026-03-10&to=2026-03-01")
        .acting_as(&admin)
        .await
        .assert_invalid(&["from"]);
    app.get("/panel/api/reports/daily-sales?from=2025-01-01&to=2026-03-01")
        .acting_as(&admin)
        .await
        .assert_invalid(&["from"]);
    // An oversized page falls back to the default instead of reading the whole trail.
    app.get("/panel/api/audit-logs?per_page=500")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("per_page", 25);

    Ok(())
}

#[laravel::test]
async fn sensitive_actions_leave_an_audit_trail(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let (_, figure) = product_in(&tenant, "Figura Goku", "120", 10).await?;
    let (_, placed) = place_order(&app, &tenant, &figure, 1, "120").await;
    let order = mark_paid(placed["id"].as_u64().unwrap()).await?;

    app.post(format!("/panel/api/orders/{}/status-changes", order.id))
        .acting_as(&admin)
        .json(json!({ "status": "preparing", "comment": "Empacando" }))
        .await
        .assert_ok();
    app.post(format!("/panel/api/variants/{}/movements", figure.id))
        .acting_as(&admin)
        .json(json!({ "movement_type": "in", "quantity": 5, "notes": "Reposición" }))
        .await
        .assert_created();

    let seller_membership = app::models::Membership::query()
        .filter(app::models::Membership::user_id.eq(seller.id))
        .first()
        .await?
        .unwrap();
    app.patch(format!("/panel/api/members/{}", seller_membership.id))
        .acting_as(&admin)
        .json(json!({ "role": "admin" }))
        .await
        .assert_ok();
    // Saving the same role again changes nothing, so it is not logged twice.
    app.patch(format!("/panel/api/members/{}", seller_membership.id))
        .acting_as(&admin)
        .json(json!({ "role": "admin" }))
        .await
        .assert_ok();

    let logs = AuditLog::query()
        .filter(AuditLog::tenant_id.eq(tenant.id))
        .order_by(AuditLog::id)
        .get()
        .await?;
    let actions: Vec<AuditAction> = logs.iter().map(|log| log.action).collect();
    assert_eq!(
        actions,
        [
            AuditAction::OrderStatusChanged,
            AuditAction::StockAdjusted,
            AuditAction::MemberRoleChanged,
        ]
    );
    assert!(logs.iter().all(|log| log.user_id == Some(admin.id)));
    assert!(logs.iter().all(|log| log.ip_address.is_some()));
    let metadata = logs[0].metadata_json.as_ref().unwrap();
    assert_eq!(metadata["from"], "paid");
    assert_eq!(metadata["to"], "preparing");
    assert_eq!(logs[2].metadata_json.as_ref().unwrap()["from"], "seller");

    let listed = app
        .get("/panel/api/audit-logs?action=stock_adjusted")
        .acting_as(&admin)
        .await;
    listed.assert_ok().assert_json_path("total", 1);
    assert_eq!(listed.json()["data"][0]["author_name"], admin.name.as_str());

    let other = Tenant::factory().create().await?;
    let outsider = member_of(&other, Role::Admin).await?;
    app.get("/panel/api/audit-logs")
        .acting_as(&outsider)
        .await
        .assert_ok()
        .assert_json_path("total", 0);

    Ok(())
}

#[laravel::test]
async fn provider_tokens_never_reach_the_audit_trail(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;

    app.put("/panel/api/company-settings")
        .acting_as(&admin)
        .json(json!({
            "legal_name": "Weaboo Store S.A.C.",
            "ruc": "20600000005",
            "fiscal_address": "Av. Arequipa 1234, Lince",
            "ubigeo": "150116",
            "tax_regime": "mype",
            "igv_rate": "18",
        }))
        .await
        .assert_ok();
    app.put("/panel/api/company-settings/provider")
        .acting_as(&admin)
        .json(json!({
            "provider_url": "https://demo.nubefact.com/api/v1/abc",
            "provider_token": "secret-token-123",
        }))
        .await
        .assert_ok();

    let logs = AuditLog::query()
        .filter(AuditLog::tenant_id.eq(tenant.id))
        .get()
        .await?;
    assert_eq!(logs.len(), 2);
    let trail = serde_json::to_string(&logs.iter().map(|log| &log.metadata_json).collect::<Vec<_>>()).unwrap();
    assert!(!trail.contains("secret-token-123"));
    assert!(trail.contains("\"token_changed\":true"));

    Ok(())
}

#[laravel::test]
async fn collected_sales_export_to_a_safe_csv(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant, Role::Admin).await?;
    let seller = member_of(&tenant, Role::Seller).await?;
    let (_, figure) = product_in(&tenant, "Figura Goku", "120", 10).await?;

    let (_, paid) = place_order(&app, &tenant, &figure, 1, "120").await;
    let mut paid = mark_paid(paid["id"].as_u64().unwrap()).await?;
    update!(paid {
        billing_name: "=HYPERLINK(\"http://x\")".to_string(),
    })
    .await?;
    let (_, unpaid) = place_order(&app, &tenant, &figure, 2, "240").await;

    // Without dates the export covers the current month in Lima.
    let today = laravel::now().in_tz("America/Lima")?.date();
    let export = app.get("/panel/api/reports/sales-export").acting_as(&admin).await;
    export
        .assert_ok()
        .assert_download(&format!("ventas-{}-a-{today}.csv", today.first_of_month()));
    let csv = export.text();
    let lines: Vec<&str> = csv.trim_end().split("\r\n").collect();
    assert!(lines[0].starts_with("\u{feff}\"Pedido\",\"Fecha\""));
    assert_eq!(lines.len(), 2, "only the collected order is exported");
    assert!(lines[1].contains(&format!("\"{}\"", paid.order_number)));
    assert!(lines[1].contains("\"'=HYPERLINK(\"\"http://x\"\")\""));
    assert!(lines[1].contains("\"120.00\""));
    assert!(!csv.contains(unpaid["order_number"].as_str().unwrap()));

    app.get("/panel/api/reports/sales-export")
        .acting_as(&seller)
        .await
        .assert_forbidden();

    Ok(())
}
