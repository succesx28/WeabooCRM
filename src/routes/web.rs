use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::catalog::{
    categories, category_options, category_pages, product_images, product_pages, product_variants, products,
    stock_movements,
};
use crate::http::handlers::crm::{
    assignees, crm_pages, customer_activities, customer_orders, customers, lead_activities, lead_conversions, leads,
    opportunities,
};
use crate::http::handlers::dashboard_widgets;
use crate::http::handlers::sales::{order_pages, order_status_changes, orders as panel_orders};
use crate::http::handlers::storefront::{cart_items, cart_pages, carts, checkout_pages, home, order_payments, orders};
use crate::http::handlers::{current_tenant, dashboard, members, order_tracking, sessions, storefront, users, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.prefix("/tienda/{tenant:slug}").group(|route| {
        route.get("/", home::show);
        route.get("/productos/{product:slug}", storefront::product_pages::show);
        route.get("/carrito", cart_pages::show);
        route.get("/checkout", checkout_pages::show);

        route.prefix("/api").group(|route| {
            route.get("/productos", storefront::products::index);
            route.get("/carrito", carts::show);

            route
                .middleware(Throttle::per_minute(60).bucket("cart"))
                .group(|route| {
                    route.post("/carrito/items", cart_items::store);
                    route.patch("/carrito/items/{cart_item}", cart_items::update);
                    route.delete("/carrito/items/{cart_item}", cart_items::destroy);
                });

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
            route.get("/clientes", crm_pages::customers);
            route.get("/clientes/{customer}", crm_pages::customer);
            route.get("/prospectos", crm_pages::leads);
            route.get("/prospectos/{lead}", crm_pages::lead);
            route.get("/oportunidades", crm_pages::opportunities);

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

                route.get("/crm/assignees", assignees::index);
                route.get("/dashboard/leads", dashboard_widgets::leads_summary);
                route.get("/dashboard/opportunities", dashboard_widgets::opportunities_summary);
                route.get("/dashboard/orders", dashboard_widgets::orders_by_status);

                route.patch("/images/{product_image}", product_images::update);
                route.delete("/images/{product_image}", product_images::destroy);
            });
        });
    });

    route.fallback(async || laravel::abort(404));
}
