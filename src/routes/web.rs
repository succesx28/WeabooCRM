use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::billing::{
    billing_pages, company_settings, document_credit_notes, document_files, document_series, document_submissions,
    document_voids, order_delivery_guides, order_documents, provider_settings, sales_documents,
};
use crate::http::handlers::catalog::{
    categories, category_options, category_pages, product_images, product_pages, product_variants, products,
    stock_movements,
};
use crate::http::handlers::crm::{
    assignees, crm_pages, customer_activities, customer_orders, customers, lead_activities, lead_conversions, leads,
    opportunities,
};
use crate::http::handlers::dashboard_widgets;
use crate::http::handlers::inbox::{
    conversation_customers, conversation_messages, conversation_reads, conversations, inbox_pages, message_media,
    unread_conversations, whatsapp_settings,
};
use crate::http::handlers::reports::{
    audit_logs, audit_pages, daily_sales, report_pages, sales_exports, sales_summary, top_customers, top_products,
};
use crate::http::handlers::sales::{
    deliveries, delivery_operators, delivery_pages, delivery_settings, delivery_updates, order_pages,
    order_status_changes, orders as panel_orders,
};
use crate::http::handlers::storefront::{cart_items, cart_pages, carts, checkout_pages, home, order_payments, orders};
use crate::http::handlers::todo::{task_assignees, task_comments, task_history, task_pages, task_stats, tasks};
use crate::http::handlers::{
    current_tenant, dashboard, members, order_tracking, sessions, store_profiles, storefront, users, welcome,
};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.prefix("/tienda/{tenant:slug}").group(|route| {
        route.get("/", home::show);
        route.get("/productos/{product:slug}", storefront::product_pages::show);
        route.get("/carrito", cart_pages::show);
        route.get("/checkout", checkout_pages::show);
        route.get("/privacidad", storefront::legal_pages::privacy);
        route.get("/terminos", storefront::legal_pages::terms);

        route.prefix("/api").group(|route| {
            route.get("/productos", storefront::products::index);
            route.get("/carrito", carts::show);
            route.get("/horarios-de-entrega", storefront::delivery_slots::index);

            route
                .middleware(Throttle::per_minute(60).bucket("cart"))
                .group(|route| {
                    route.post("/carrito/items", cart_items::store);
                    route.patch("/carrito/items/{cart_item}", cart_items::update);
                    route.delete("/carrito/items/{cart_item}", cart_items::destroy);
                });

            route
                .post("/contacto", storefront::contact_requests::store)
                .middleware(Throttle::per_minute(5).bucket("contact"));
            route
                .post("/pedidos", orders::store)
                .middleware(Throttle::per_minute(10).bucket("checkout"));
            route
                .post("/pedidos/{order}/pagos", order_payments::store)
                .middleware(Throttle::per_minute(10).bucket("payments"));
        });
    });

    route.get("/pedido", order_tracking::index);
    route
        .get("/pedido/{tracking_code}", order_tracking::show)
        .middleware(Throttle::per_minute(20).bucket("tracking"));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route.post("/login", sessions::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);

        route.prefix("/panel").group(|route| {
            route.get("/", dashboard::show);
            route.get("/usuarios", users::index);
            route.put("/empresa-actual", current_tenant::update);

            route.get("/catalogo/categorias", category_pages::index);
            route.get("/catalogo/productos", product_pages::index);
            route.get("/catalogo/productos/{product}", product_pages::edit);
            route.get("/pedidos", order_pages::index);
            route.get("/pedidos/{order}", order_pages::show);
            route.get("/entregas", delivery_pages::index);
            route.get("/clientes", crm_pages::customers);
            route.get("/clientes/{customer}", crm_pages::customer);
            route.get("/prospectos", crm_pages::leads);
            route.get("/prospectos/{lead}", crm_pages::lead);
            route.get("/oportunidades", crm_pages::opportunities);
            route.get("/tareas", task_pages::index);
            route.get("/tareas/{task}", task_pages::show);
            route.get("/empresa", billing_pages::company);
            route.get("/documentos/{sales_document}", billing_pages::document);
            route.get("/reportes", report_pages::index);
            route.get("/auditoria", audit_pages::index);
            route.get("/whatsapp", inbox_pages::index);
            route.get("/configuracion/whatsapp", inbox_pages::settings);

            route.prefix("/api").group(|route| {
                route.get("/members", members::index);
                route.post("/members", members::store);
                route.patch("/members/{membership}", members::update);

                route.get("/categories", categories::index);
                route.post("/categories", categories::store);
                route.get("/categories/options", category_options::index);
                route.patch("/categories/{category}", categories::update);

                route.get("/products", products::index);
                route.post("/products", products::store);
                route.get("/products/{product}", products::show);
                route.patch("/products/{product}", products::update);
                route.post("/products/{product}/variants", product_variants::store);
                route.post("/products/{product}/images", product_images::store);

                route.patch("/variants/{product_variant}", product_variants::update);
                route.get("/variants/{product_variant}/movements", stock_movements::index);
                route.post("/variants/{product_variant}/movements", stock_movements::store);

                route.get("/orders", panel_orders::index);
                route.get("/orders/{order}", panel_orders::show);
                route.post("/orders/{order}/status-changes", order_status_changes::store);
                route.get("/orders/{order}/documents", order_documents::index);
                route.post("/orders/{order}/documents", order_documents::store);
                route.post("/orders/{order}/delivery-guides", order_delivery_guides::store);
                route.get("/store-profile", store_profiles::show);
                route.put("/store-profile", store_profiles::update);
                route.get("/deliveries", deliveries::index);
                route.put("/deliveries/{delivery}", deliveries::update);
                route.post("/deliveries/{delivery}/updates", delivery_updates::store);
                route.get("/delivery-operators", delivery_operators::index);
                route.get("/delivery-settings", delivery_settings::show);
                route.put("/delivery-settings", delivery_settings::update);

                route.get("/company-settings", company_settings::show);
                route.put("/company-settings", company_settings::update);
                route.get("/company-settings/provider", provider_settings::show);
                route.put("/company-settings/provider", provider_settings::update);
                route.get("/document-series", document_series::index);
                route.post("/document-series", document_series::store);
                route.patch("/document-series/{document_series}", document_series::update);
                route.get("/sales-documents/{sales_document}", sales_documents::show);
                route.post("/sales-documents/{sales_document}/void", document_voids::store);
                route.post(
                    "/sales-documents/{sales_document}/credit-notes",
                    document_credit_notes::store,
                );
                route.post(
                    "/sales-documents/{sales_document}/submission",
                    document_submissions::store,
                );
                route.get("/sales-documents/{sales_document}/file", document_files::show);

                route.get("/customers", customers::index);
                route.post("/customers", customers::store);
                route.get("/customers/{customer}", customers::show);
                route.patch("/customers/{customer}", customers::update);
                route.get("/customers/{customer}/orders", customer_orders::index);
                route.get("/customers/{customer}/activities", customer_activities::index);
                route.post("/customers/{customer}/activities", customer_activities::store);

                route.get("/leads", leads::index);
                route.post("/leads", leads::store);
                route.get("/leads/{lead}", leads::show);
                route.patch("/leads/{lead}", leads::update);
                route.post("/leads/{lead}/conversion", lead_conversions::store);
                route.get("/leads/{lead}/activities", lead_activities::index);
                route.post("/leads/{lead}/activities", lead_activities::store);

                route.get("/opportunities", opportunities::index);
                route.post("/opportunities", opportunities::store);
                route.patch("/opportunities/{opportunity}", opportunities::update);

                route.get("/tasks", tasks::index);
                route.post("/tasks", tasks::store);
                route.get("/tasks/stats", task_stats::index);
                route.get("/tasks/assignees", task_assignees::index);
                route.get("/tasks/{task}", tasks::show);
                route.patch("/tasks/{task}", tasks::update);
                route.delete("/tasks/{task}", tasks::destroy);
                route.get("/tasks/{task}/comments", task_comments::index);
                route.post("/tasks/{task}/comments", task_comments::store);
                route.get("/tasks/{task}/history", task_history::index);

                route.get("/crm/assignees", assignees::index);
                route.get("/dashboard/leads", dashboard_widgets::leads_summary);
                route.get("/dashboard/opportunities", dashboard_widgets::opportunities_summary);
                route.get("/dashboard/orders", dashboard_widgets::orders_by_status);
                route.get("/dashboard/deliveries", dashboard_widgets::deliveries_today);
                route.get("/dashboard/sales", dashboard_widgets::sales);

                route.get("/reports/sales-summary", sales_summary::index);
                route.get("/reports/daily-sales", daily_sales::index);
                route.get("/reports/top-products", top_products::index);
                route.get("/reports/top-customers", top_customers::index);
                route.get("/reports/sales-export", sales_exports::index);
                route.get("/audit-logs", audit_logs::index);

                route.get("/conversations", conversations::index);
                route.get("/conversations/unread", unread_conversations::show);
                route.get("/conversations/{conversation}", conversations::show);
                route.patch("/conversations/{conversation}", conversations::update);
                route.post("/conversations/{conversation}/read", conversation_reads::store);
                route.post("/conversations/{conversation}/customer", conversation_customers::store);
                route.get("/whatsapp-messages/{whatsapp_message}/media", message_media::show);
                route.get("/conversations/{conversation}/messages", conversation_messages::index);
                route
                    .post("/conversations/{conversation}/messages", conversation_messages::store)
                    .middleware(Throttle::per_minute(30).bucket("whatsapp-replies"));
                route.get("/whatsapp-account", whatsapp_settings::show);
                route.put("/whatsapp-account", whatsapp_settings::update);

                route.patch("/images/{product_image}", product_images::update);
                route.delete("/images/{product_image}", product_images::destroy);
            });
        });
    });

    route.fallback(async || laravel::abort(404));
}
