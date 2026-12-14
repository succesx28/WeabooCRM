# WEABOOCRM — Plan maestro de desarrollo
## CRM + Ecommerce + pedidos + pagos + facturación electrónica para Perú

> Documento de ejecución para Claude Code. Proyecto existente: `weaboocrm`.
> Stack objetivo: Laravel for Rust + React + MySQL.
> Idioma de la interfaz: español. Moneda inicial: PEN (S/).
> Zona horaria: `America/Lima`.

---

## 0. Instrucción principal para Claude

Trabaja **sobre el proyecto existente `weaboocrm`**. No crees otro proyecto ni reemplaces archivos de configuración sin inspeccionarlos primero.

Antes de programar:

1. Inspecciona el repositorio completo: estructura, `Cargo.toml`, `package.json`, rutas, configuración, componentes, autenticación, migraciones y pruebas.
2. Ejecuta los comandos de diagnóstico disponibles y comprueba qué versión exacta de Laravel for Rust está instalada.
3. Lee la documentación oficial correspondiente a esa versión y las skills de agente que incluya el proyecto.
4. Comprueba de forma práctica que MySQL funciona con la versión instalada. No asumas que todas las funciones de Laravel PHP, Composer, Eloquent, Artisan o sus paquetes existen en Laravel Rust.
5. Identifica qué partes del frontend React ya existen y reutilízalas.
6. Presenta un resumen de lo encontrado, riesgos, dependencias faltantes y un plan de implementación por oleadas.
7. No borres ni sobrescribas trabajo existente sin justificarlo y pedir confirmación cuando pueda causar pérdida de datos.

**No inventes APIs, macros, comandos, paquetes ni características del framework.** Si algo de la documentación no coincide con la versión del repositorio, prioriza la API real instalada y deja constancia.

### Regla de implementación

Construye una aplicación modular en un solo backend (monolito modular). No introduzcas microservicios, Kubernetes, event sourcing completo ni abstracciones innecesarias. Mantén límites claros entre módulos y encapsula las integraciones externas.

Al finalizar **cada oleada**:

- Ejecuta compilación/checks del backend y frontend.
- Crea o completa las pruebas de esa oleada.
- Ejecuta todas las pruebas relevantes.
- Corrige errores antes de pasar a la siguiente oleada.
- Actualiza este documento marcando lo completado, lo pendiente y decisiones técnicas.
- Resume archivos creados/modificados, comandos ejecutados y resultados reales.

No generes todo el sistema de una sola vez. Avanza en orden y espera revisión si hay una decisión de negocio o integración que requiera credenciales.

---

# 1. Visión del producto

WEABOOCRM será una plataforma web que integra:

1. Landing page pública.
2. Ecommerce con catálogo, productos y variantes.
3. Carrito y checkout.
4. Selección de fecha, horario y ubicación de entrega.
5. Pasarela de pago (Culqi como primera opción).
6. Gestión de pedidos y seguimiento público.
7. CRM de clientes, prospectos y oportunidades.
8. Panel de ventas y administración.
9. Gestión de productos, inventario básico y precios.
10. Documentos de venta: boleta, factura y guía de remisión cuando corresponda.
11. Integración de facturación electrónica peruana mediante proveedor autorizado/compatible con SUNAT.
12. Inbox de WhatsApp integrado mediante WhatsApp Business Platform / Cloud API.
13. Tablero de tareas To-do para vendedores y administradores.
14. Roles, permisos, auditoría y reportes básicos.

## Objetivo de simplicidad

WEABOOCRM será un SaaS **multi-tenant desde la primera versión**: varias empresas podrán registrarse y operar en la misma aplicación, cada una con sus propios usuarios, clientes, productos, pedidos, pagos, documentos, conversaciones, tareas y configuración. Ningún tenant podrá consultar ni modificar información de otro tenant. El administrador de plataforma podrá gestionar los tenants; los administradores de cada tenant solo gestionarán su propia empresa. Mantener la implementación sencilla: comenzar evaluando una base de datos compartida con `tenant_id` en todas las tablas pertenecientes a un tenant. No implementar una base de datos por tenant ni microservicios salvo que exista una razón técnica y operativa demostrable.

---

# 2. Stack y decisiones técnicas

## Backend

- Laravel for Rust (no confundir con Laravel PHP ni con proyectos comunitarios de nombre parecido).
- Rust, Tokio y Axum según la implementación oficial instalada.
- MySQL.
- API JSON para módulos interactivos y operaciones del ecommerce.
- Inertia/React solo donde encaje con la estructura que ya trae el proyecto. Si el proyecto ya usa Inertia, conservarlo; no migrar a otra arquitectura por preferencia personal.
- Procesos asíncronos/colas para tareas lentas, si la versión instalada ofrece soporte estable.
- Cliente HTTP compatible con el ecosistema Rust instalado para integraciones externas.

## Frontend

- React y TypeScript si el proyecto ya está configurado así.
- Reutilizar Vite, Tailwind y componentes existentes.
- Componentes funcionales pequeños, hooks reutilizables y servicios por módulo.
- No duplicar lógica de negocio en el frontend.
- El backend valida y calcula precios, impuestos, descuentos, stock, permisos y estados.

## Base de datos

- MySQL como motor principal.
- Charset `utf8mb4`.
- Fechas almacenadas de forma consistente; convertir a `America/Lima` para la interfaz.
- Importes monetarios en `DECIMAL`, nunca `FLOAT` ni `DOUBLE`.
- Claves foráneas, índices y restricciones únicas donde corresponda.
- Migraciones versionadas y reversibles cuando el framework lo permita.

## Regla de compatibilidad Laravel Rust

Laravel for Rust está en beta y puede cambiar APIs antes de 1.0. Por eso:

- Fijar la versión/dependencias utilizadas y documentar cómo actualizar.
- No copiar código de Laravel PHP sin verificar equivalencia.
- Verificar especialmente ORM, migraciones, autenticación, autorización, sesiones, colas, broadcasting, validación y testing.
- Para cada integración, preferir HTTP REST estándar antes que depender de un SDK que no soporte Rust.
- Si una función necesaria no está disponible o no es suficientemente estable, implementar un adaptador pequeño con librerías compatibles y documentarlo. No introducir un segundo backend en PHP.
- No afirmar que una integración funciona hasta probarla en el proyecto real.

---

# 3. Convenciones obligatorias

## Snake case

Usar `snake_case` en:

- Variables.
- Funciones y métodos cuando el lenguaje lo permita.
- Campos JSON de la API.
- Columnas de base de datos.
- Nombres de tablas.
- Archivos y módulos cuando la convención del framework lo permita.

Ejemplos:

- `customer_id`
- `delivery_address`
- `get_order_status`
- `create_customer`
- `payment_status`
- `order_items`

En Rust, los tipos y traits normalmente siguen la convención idiomática `PascalCase` exigida por el lenguaje (`OrderService`, `PaymentGateway`). **No violar las convenciones obligatorias del compilador para forzar snake_case.** Los identificadores de funciones, variables, módulos y campos sí deben seguir `snake_case`.

En React/TypeScript, respetar la convención del lenguaje para componentes (`ProductTable`) y mantener `snake_case` en variables, funciones, propiedades de datos y contratos API siempre que no choque con herramientas o convenciones requeridas. Documentar cualquier excepción.

## Calidad

- Código legible y explícito.
- Funciones pequeñas y responsabilidades claras.
- Evitar controladores gigantes.
- No colocar reglas de negocio en componentes React.
- No devolver modelos internos completos si basta un DTO/response específico.
- Validar en backend toda entrada externa.
- Errores consistentes con códigos HTTP adecuados.
- No guardar secretos en Git ni en el frontend.
- No dejar credenciales reales, tokens o datos sensibles en fixtures, logs o pruebas.

---

# 4. Arquitectura propuesta

Mantener un monolito modular organizado por dominios. Ajustar los nombres de carpetas a la estructura real del framework sin forzar una estructura que el framework no soporte.

Módulos de dominio:

```text
app/
  auth/
  users/
  customers/
  leads/
  products/
  inventory/
  cart/
  orders/
  payments/
  deliveries/
  documents/
  invoicing/
  whatsapp/
  tasks/
  dashboard/
  reports/
  audit/
  shared/
```

Cada módulo debe separar, de acuerdo con las capacidades reales del framework:

- Rutas/endpoints.
- Controladores o handlers.
- Validación de entrada.
- Servicios/casos de uso.
- Acceso a datos/repositorios si realmente aporta valor.
- DTOs/serialización.
- Tipos y estados.
- Pruebas.

No crear interfaces y repositorios para cada tabla de manera mecánica. La abstracción se justifica cuando hay una regla de negocio, una integración externa o una implementación intercambiable.

## Flujo de datos

```text
React UI
  -> API client / Inertia según proyecto
    -> Endpoint
      -> Validación y autorización
        -> Servicio del módulo
          -> MySQL / integración externa
        <- DTO / JSON
  <- Actualización parcial del componente
```

## Integraciones externas encapsuladas

Definir adaptadores o servicios separados:

- `CulqiGateway`
- `SunatProvider`
- `GoogleMapsProvider` (solo si se requiere geocodificación)
- `WhatsAppCloudApi`

Los módulos de pedidos y CRM no deben depender directamente de la estructura de respuestas de proveedores externos.

---

# 5. Reglas de navegación y experiencia interactiva

Esta sección es obligatoria y aplica a todo el panel CRM y al ecommerce.

## Sin recargas completas para operaciones de módulos

- La paginación de una tabla debe consultar un endpoint y actualizar únicamente la tabla.
- Los filtros deben consultar un endpoint y actualizar únicamente el listado afectado.
- Ordenamiento, búsqueda, selección de filas y cambios de estado deben ser parciales.
- Los formularios deben enviar su información al endpoint y mostrar el resultado sin recargar toda la página.
- Los contadores y tarjetas estadísticas deben consultar endpoints específicos.
- Los dropdowns que necesitan datos (clientes, productos, vendedores, estados, etc.) deben cargar sus opciones mediante endpoints separados.
- No descargar todos los registros para filtrar en el navegador.
- No cargar catálogos grandes en el HTML inicial.
- No utilizar query params de URL para filtros, búsqueda, ordenamiento o paginación.
- Mantener los filtros en estado local del componente o en el estado de la aplicación.
- Se permite la URL normal de navegación entre páginas/módulos.
- **Excepción obligatoria:** la consulta pública de un pedido utiliza el código de seguimiento de 16 dígitos en su URL.

Ejemplo de endpoints:

```http
GET    /api/customers?page=1&per_page=20
GET    /api/customers/options
GET    /api/customers/stats
GET    /api/products?page=1&per_page=20
GET    /api/products/options
GET    /api/orders?page=1&per_page=20
GET    /api/orders/stats
GET    /api/tasks/my
GET    /api/tasks/team
```

Los parámetros de filtros de esos endpoints se envían en query/body según el método y las necesidades de la operación; la regla de no usar URL se refiere a **no reflejarlos en la URL de navegación del navegador**. Para búsquedas complejas, usar `POST` a endpoints de búsqueda si se necesita evitar query strings extensos.

## Skeleton loaders

Cada módulo debe tener skeletons propios:

- Tabla: filas y columnas simuladas.
- Cards: bloques con dimensiones similares al contenido.
- Selects: placeholder de carga.
- Detalle de pedido: bloques para cabecera, productos y entrega.
- Conversación: mensajes simulados.
- Dashboard: tarjetas y gráficos en carga.

No mostrar una pantalla vacía mientras se espera una petición. Mostrar estados de carga, error, vacío y éxito.

## Experiencia de peticiones

- Cancelar o ignorar respuestas obsoletas cuando el usuario cambia rápidamente filtros.
- Evitar solicitudes duplicadas.
- Debounce en campos de búsqueda.
- Mantener paginación y filtros en estado local.
- Actualizar datos solo después de confirmar respuesta del backend.
- Mostrar errores recuperables y botón de reintento.
- Aplicar optimistic updates solo cuando sea seguro y exista rollback.
- No usar polling agresivo para mensajería o pedidos; usar broadcasting/WebSocket si la versión y despliegue lo soportan. Si no, polling moderado y configurable como solución temporal.

---

# 6. Roles y permisos

Roles iniciales:

### `super_admin`
- Acceso total.
- Configuración general.
- Gestión de usuarios y permisos.
- Ve todas las tareas y ventas.
- Configura integraciones, documentos y datos de empresa.

### `admin`
- Gestiona operación, productos, pedidos, clientes, vendedores, tareas y reportes.
- Ve todas las tareas.
- No necesariamente puede cambiar credenciales críticas o configuración de propietario.

### `seller`
- Ve y gestiona sus prospectos/clientes asignados.
- Crea y actualiza oportunidades.
- Consulta pedidos y conversaciones permitidas.
- Crea tareas propias y asignadas.
- Ve sus tareas y las que le asignaron.
- No ve configuraciones sensibles ni datos globales no autorizados.

### `delivery_operator` (opcional)
- Consulta entregas asignadas.
- Actualiza estados de entrega y observaciones.
- No accede a datos financieros o al CRM completo.

Implementar autorización en backend para cada endpoint. Ocultar botones en React no constituye seguridad.

---

# 7. Modelo de datos inicial

Los nombres son una propuesta conceptual. Adaptar tipos y sintaxis al sistema real de migraciones de Laravel Rust. **Todas las tablas operativas listadas deben incluir `tenant_id` y sus índices/relaciones correspondientes**, salvo que la sección de tenancy justifique explícitamente que una tabla es global.

## Usuarios y acceso

### `users`
- `id`
- `name`
- `email` (unique)
- `password_hash`
- `phone`
- `is_active`
- `created_at`
- `updated_at`

### `roles`
- `id`
- `name` (unique)

### `permissions`
- `id`
- `name` (unique)

### `user_roles`
- `user_id`
- `role_id`

### `role_permissions`
- `role_id`
- `permission_id`

## CRM

### `customers`
- `id`
- `document_type` (DNI, RUC, CE, etc.)
- `document_number`
- `first_name`
- `last_name`
- `business_name`
- `email`
- `phone`
- `whatsapp_phone`
- `notes`
- `source`
- `assigned_user_id`
- `created_at`
- `updated_at`

Evitar duplicados por tipo y número de documento cuando el dato exista. El email o teléfono no siempre es único.

### `leads`
- `id`
- `customer_id` nullable
- `title`
- `source`
- `status`
- `estimated_value`
- `assigned_user_id`
- `next_follow_up_at`
- `notes`
- `created_at`
- `updated_at`

### `sales_opportunities`
- `id`
- `customer_id`
- `lead_id` nullable
- `title`
- `stage`
- `estimated_amount`
- `expected_close_date`
- `assigned_user_id`
- `notes`

### `customer_activities`
- `id`
- `customer_id`
- `user_id`
- `activity_type`
- `description`
- `occurred_at`

## Catálogo

### `categories`
- `id`
- `name`
- `slug` (unique)
- `description`
- `is_active`

### `products`
- `id`
- `category_id`
- `name`
- `slug` (unique)
- `description`
- `base_price` DECIMAL
- `sku` nullable
- `is_active`
- `is_featured`
- `created_at`
- `updated_at`

### `product_variants`
- `id`
- `product_id`
- `name` (ejemplo: talla M / color negro)
- `sku` (unique si se proporciona)
- `price` DECIMAL
- `stock_quantity`
- `attributes_json`
- `is_active`

### `product_images`
- `id`
- `product_id`
- `variant_id` nullable
- `image_path`
- `sort_order`
- `is_primary`

Para la primera versión, `attributes_json` puede guardar combinaciones simples como talla, color, material o presentación. No crear un motor complejo de atributos hasta que el catálogo lo necesite.

### `inventory_movements`
- `id`
- `variant_id`
- `movement_type` (in, out, adjustment, reservation, release)
- `quantity`
- `reference_type`
- `reference_id`
- `notes`
- `created_by`
- `created_at`

El stock debe modificarse en transacciones y no confiar en el valor enviado por React.

## Carrito y pedidos

### `carts`
- `id`
- `customer_id` nullable
- `session_token_hash` nullable
- `status`
- `expires_at`

### `cart_items`
- `id`
- `cart_id`
- `product_id`
- `variant_id` nullable
- `quantity`
- `unit_price_snapshot`

### `orders`
- `id`
- `order_number` (interno, único y legible)
- `tracking_code_hash` (hash del código público de 16 dígitos)
- `customer_id`
- `seller_id` nullable
- `status`
- `payment_status`
- `subtotal`
- `discount_total`
- `tax_total`
- `shipping_total`
- `grand_total`
- `currency` (PEN)
- `customer_notes`
- `created_at`
- `updated_at`

### `order_items`
- `id`
- `order_id`
- `product_id`
- `variant_id` nullable
- `product_name_snapshot`
- `variant_name_snapshot`
- `sku_snapshot`
- `quantity`
- `unit_price`
- `discount_amount`
- `tax_amount`
- `line_total`

Guardar snapshots para que el historial no cambie cuando el producto o su precio se modifiquen después.

### `order_status_history`
- `id`
- `order_id`
- `old_status`
- `new_status`
- `comment`
- `changed_by` nullable
- `created_at`

## Entrega

### `deliveries`
- `id`
- `order_id`
- `delivery_date`
- `delivery_time_start`
- `delivery_time_end`
- `recipient_name`
- `recipient_phone`
- `address_text`
- `reference`
- `district`
- `province`
- `department`
- `latitude` DECIMAL nullable
- `longitude` DECIMAL nullable
- `google_maps_url` nullable
- `delivery_status`
- `delivery_notes`
- `assigned_operator_id` nullable

El cliente debe poder:

- Elegir fecha disponible.
- Elegir rango horario.
- Escribir dirección.
- Escribir referencia.
- Pegar un enlace de Google Maps, o
- Seleccionar el punto exacto en un mapa.

Guardar coordenadas y dirección textual. El enlace de Maps es complementario; no debe ser la única fuente de ubicación. Validar rangos de latitud/longitud. Mostrar confirmación de dirección antes de pagar.

No exponer claves privadas de Google Maps en React. Si se usa Google Maps JavaScript API, la clave pública debe restringirse por dominio y APIs. Considerar costos y cuotas. La primera versión puede permitir pegar un enlace y seleccionar coordenadas con mapa solo si se configura la API.

## Pagos

### `payments`
- `id`
- `order_id`
- `provider` (culqi inicialmente)
- `provider_payment_id` nullable
- `provider_order_id` nullable
- `payment_method`
- `amount`
- `currency`
- `status`
- `paid_at` nullable
- `raw_response_json` (sin datos de tarjeta ni secretos)
- `created_at`
- `updated_at`

### `payment_webhook_events`
- `id`
- `provider`
- `provider_event_id` nullable
- `event_type`
- `payload_json`
- `processing_status`
- `processed_at`
- `created_at`

Usar idempotencia: el mismo webhook o evento no puede cobrar ni marcar pagado dos veces. Crear índices únicos para IDs de evento del proveedor cuando estén disponibles.

## Documentos tributarios y remisión

### `sales_documents`
- `id`
- `order_id`
- `customer_id`
- `document_type` (invoice, receipt, delivery_guide, internal_dispatch_note)
- `series`
- `correlative`
- `full_number`
- `issue_date`
- `currency`
- `subtotal`
- `tax_total`
- `total`
- `sunat_status`
- `provider_status`
- `xml_path` nullable
- `pdf_path` nullable
- `cdr_path` nullable
- `provider_response_json`
- `created_by`
- `created_at`

### `company_settings`
- `id`
- `legal_name`
- `trade_name`
- `ruc`
- `fiscal_address`
- `ubigeo`
- `tax_regime`
- `igv_rate`
- `invoice_provider`
- `created_at`
- `updated_at`

No guardar certificados o credenciales tributarias en texto plano. Usar almacenamiento de secretos o cifrado adecuado.

## Tareas

### `tasks`
- `id`
- `title`
- `description`
- `status` (todo, in_progress, done, cancelled)
- `priority` (low, medium, high, urgent)
- `assigned_to`
- `created_by`
- `due_at`
- `completed_at`
- `related_type` nullable
- `related_id` nullable
- `created_at`
- `updated_at`

### `task_comments`
- `id`
- `task_id`
- `user_id`
- `comment`
- `created_at`

### `task_activity_logs`
- `id`
- `task_id`
- `user_id`
- `action`
- `metadata_json`
- `created_at`

Regla de visibilidad: vendedor ve sus tareas (creadas por él, asignadas a él o permitidas por política); admin y super_admin pueden ver todas.

## WhatsApp

### `whatsapp_accounts`
- `id`
- `provider`
- `business_account_id`
- `phone_number_id`
- `display_phone_number`
- `is_active`
- `created_at`

### `conversations`
- `id`
- `customer_id`
- `whatsapp_account_id`
- `status` (open, pending, closed)
- `assigned_user_id` nullable
- `last_message_at`
- `created_at`
- `updated_at`

### `messages`
- `id`
- `conversation_id`
- `provider_message_id` nullable
- `direction` (inbound, outbound)
- `message_type`
- `content`
- `media_url` nullable
- `delivery_status`
- `sent_at`
- `received_at`
- `created_at`

### `whatsapp_webhook_events`
- `id`
- `provider_event_id` nullable
- `payload_json`
- `processing_status`
- `created_at`

Guardar únicamente los datos necesarios y aplicar políticas de privacidad y retención. No almacenar tokens de acceso en tablas de uso general.

## Auditoría

### `audit_logs`
- `id`
- `user_id` nullable
- `action`
- `entity_type`
- `entity_id`
- `metadata_json`
- `ip_address` (si la política lo permite)
- `created_at`

Registrar operaciones críticas: cambio de estado de pedido, devolución, emisión/anulación de comprobante, cambio de permisos, ajustes de stock y asignaciones.

---

# 8. Ecommerce y experiencia del comprador

## Landing page

Secciones iniciales:

- Header y navegación.
- Hero/banner configurable.
- Categorías.
- Productos destacados.
- Catálogo.
- Beneficios y medios de pago.
- Contacto/WhatsApp.
- Footer con datos del negocio, políticas y términos.

Debe ser responsive, accesible y optimizada para carga. Imágenes optimizadas y carga diferida cuando corresponda.

## Catálogo y variantes

El cliente puede:

1. Ver categorías y productos.
2. Entrar al detalle del producto.
3. Seleccionar una variante (talla, color, presentación, etc.).
4. Ver el precio final y disponibilidad.
5. Seleccionar cantidad.
6. Añadir al carrito.

La variante debe determinar precio y stock si tiene configuración propia. Si no hay variantes, utilizar el producto base.

El backend debe validar nuevamente precio, variante, stock y estado activo al confirmar el pedido.

## Checkout

Campos mínimos:

- Nombre y apellidos o razón social.
- Tipo y número de documento, según documento solicitado.
- Email.
- Teléfono/WhatsApp.
- Dirección de entrega.
- Referencia.
- Fecha de entrega.
- Rango horario.
- Coordenadas o link de Google Maps.
- Observaciones.
- Tipo de comprobante requerido (boleta o factura).
- Datos fiscales necesarios para factura (RUC y razón social).

No pedir datos tributarios que no sean necesarios para el tipo de comprobante.

## Número público de seguimiento

Al crear el pedido, generar un código aleatorio criptográficamente seguro de **16 dígitos numéricos**.

Requisitos:

- No usar IDs incrementales.
- No usar `rand()` no criptográfico.
- Generar con el generador criptográfico disponible en Rust.
- Verificar colisión antes de guardar.
- Mostrarlo al cliente una vez creado el pedido y enviarlo por email/WhatsApp si están configurados.
- Guardar un hash del código para reducir el impacto de una filtración de base de datos.
- El código no debe ser el ID interno de la orden.
- Aplicar rate limit, respuestas genéricas ante códigos inválidos y protección contra enumeración.
- No permitir cambios de dirección, cancelación ni acceso a información sensible solo con el código. Para acciones sensibles exigir verificación adicional.

Ruta pública obligatoria:

```text
/pedido/{tracking_code}
```

El código debe tener exactamente 16 dígitos. Esta es la excepción a la regla de no usar filtros/estado en la URL.

El endpoint público devolverá solo:

- Número de pedido visible.
- Estado actual.
- Fechas relevantes.
- Resumen limitado de productos.
- Estado de pago.
- Estado de entrega.
- Última actualización.

No devolver DNI/RUC completo, email, teléfono completo, datos internos, notas privadas ni información del vendedor.

---

# 9. Flujo de pedido y pago

Estados recomendados:

### Pedido
- `pending_payment`
- `paid`
- `preparing`
- `ready_for_delivery`
- `out_for_delivery`
- `delivered`
- `cancelled`
- `refunded`

### Pago
- `pending`
- `processing`
- `paid`
- `failed`
- `expired`
- `refunded`
- `partially_refunded`

Flujo:

1. Cliente añade productos al carrito.
2. Checkout envía productos, variantes, cantidades, datos y entrega.
3. Backend recalcula todos los importes.
4. Backend verifica disponibilidad y reserva stock de forma transaccional con expiración.
5. Backend crea pedido `pending_payment` y un pago pendiente.
6. Backend inicia pago con Culqi.
7. Frontend muestra checkout/tokenización según la integración oficial elegida.
8. Culqi notifica el resultado mediante webhook.
9. Backend valida el evento y lo procesa idempotentemente.
10. Solo una confirmación válida del proveedor puede marcar el pago como pagado.
11. Se confirma la reserva de stock y el pedido pasa a `paid`.
12. Se registra el evento en historial.
13. Se dispara la emisión del comprobante según configuración y reglas del negocio.
14. Se notifica al cliente.
15. El equipo prepara y coordina entrega.
16. Se actualizan estados hasta `delivered`.

**Nunca confiar únicamente en la redirección del navegador para confirmar un pago.** La confirmación definitiva debe venir del backend tras validar el evento/estado con el proveedor.

Manejar pagos pendientes asincrónicos, expiraciones, reintentos, cancelaciones, devoluciones y webhooks duplicados.

---

# 10. Pasarela de pago: Culqi

## Primera opción

Implementar Culqi como primer proveedor, pero detrás de una interfaz/adaptador de pagos para permitir evaluar otro proveedor más adelante.

Documentación de referencia:

- https://docs.culqi.com/es/documentacion/pagos-online
- https://docs.culqi.com/es/documentacion/pagos-online/webhooks/
- https://apidocs.culqi.com/
- https://culqi.com/precios/

La tarifa publicada consultada muestra como referencia para pagos online tarjetas nacionales/Yape alrededor de 3.44% y una comisión fija de US$ 0.20 por operación; las tarifas pueden variar por medio de pago, condiciones comerciales, volumen y actualización del proveedor. **No hardcodear comisiones como si fueran permanentes.** Verificar el tarifario y contrato vigentes al contratar.

## Seguridad

- Claves privadas solo en variables de entorno/secret manager.
- Claves públicas pueden utilizarse en frontend según documentación.
- Separar llaves test y live.
- No registrar tokens, PAN, CVV ni datos de tarjeta.
- No almacenar información de tarjeta.
- Validar firma/autenticidad del webhook según el mecanismo oficial vigente. Si el proveedor no ofrece firma para un evento, consultar el evento/orden desde backend usando la llave privada antes de cambiar estados.
- Registrar ID de evento y resultado de procesamiento.
- Responder al webhook de forma rápida y mover trabajo pesado a cola cuando exista soporte.

Variables orientativas:

```env
CULQI_PUBLIC_KEY=
CULQI_SECRET_KEY=
CULQI_WEBHOOK_SECRET=
CULQI_ENVIRONMENT=test
```

Los nombres exactos se deben adaptar a la documentación y al mecanismo real de validación del proveedor.

## Comparar alternativas

Antes de activar producción, comparar al menos Culqi con Niubiz e Izipay en:

- Comisión por tarjeta nacional/internacional.
- Comisión fija.
- Yape/Plin y billeteras.
- Costo de afiliación y mantenimiento.
- Plazo de abono.
- Contracargos y devoluciones.
- Calidad de documentación y soporte.
- Compatibilidad con el flujo de checkout.

No declarar que Culqi es la más barata sin una comparación vigente y basada en el volumen real del negocio.

---

# 11. Facturación electrónica y documentos SUNAT

## Alcance

Desde el pedido se debe poder consultar y gestionar:

- Boleta electrónica.
- Factura electrónica.
- Nota de crédito (fase posterior si se necesita).
- Nota de débito (fase posterior si se necesita).
- Guía de remisión electrónica cuando corresponda.
- Orden/nota interna de despacho o remisión para uso operativo.

**No confundir una orden de remisión interna con una Guía de Remisión Electrónica válida ante SUNAT.** Son documentos distintos.

## Estrategia recomendada

Crear una capa `SunatProvider` y comenzar integrando un proveedor de facturación electrónica/PSE/OSE que ofrezca API, soporte para el régimen del negocio, emisión de boletas/facturas, XML, CDR y PDF.

No asumir que existe una API pública única de SUNAT que permita resolver todo el proceso con una simple llamada. Revisar requisitos vigentes de SUNAT, modalidad de emisión, certificados, firma, catálogos, contingencias y obligaciones del contribuyente antes de elegir el proveedor.

El sistema debe guardar:

- Tipo y número de comprobante.
- Serie y correlativo.
- Datos del emisor y receptor usados al emitir.
- Detalle e importes tributarios.
- Estado de envío/aceptación/rechazo.
- XML firmado, CDR y PDF cuando el proveedor los entregue.
- Respuesta y código de error.
- Fecha de emisión y consulta.

## Estados

- `draft`
- `pending_submission`
- `accepted`
- `rejected`
- `voided`
- `error`

No marcar un comprobante como aceptado por SUNAT hasta recibir confirmación válida del proveedor/SUNAT.

## Reglas

- No inventar series ni correlativos sin reglas de negocio.
- Manejar concurrencia en la asignación de correlativos.
- No editar silenciosamente comprobantes emitidos.
- Para correcciones, seguir el mecanismo tributario correspondiente.
- La emisión debe ser idempotente para evitar duplicados ante reintentos.
- Separar pedido, pago y comprobante: un pedido pagado no equivale automáticamente a comprobante aceptado.
- Poder reintentar consultas/envíos fallidos sin duplicar emisión.
- Registrar quién emitió, anuló o gestionó el documento.

Antes de integrar, confirmar con el negocio su régimen tributario, tipo de contribuyente, obligación de emitir guía, tratamiento del IGV y proveedor elegido. No ofrecer asesoría tributaria como sustituto de un contador.

---

# 12. CRM: clientes, prospectos y ventas

## Clientes

Pantalla de listado con:

- Nombre/razón social.
- Documento parcialmente oculto.
- Teléfono.
- Email.
- Origen.
- Vendedor asignado.
- Última actividad.
- Número de pedidos.
- Total comprado.

Acciones: crear, editar, ver detalle, asignar vendedor, registrar actividad y consultar pedidos.

## Prospectos (leads)

- Crear prospecto manualmente.
- Capturar desde formulario de landing.
- Convertir prospecto en cliente sin duplicar datos.
- Asignar vendedor.
- Definir origen (web, WhatsApp, referido, redes, campaña, manual).
- Etapas configurables sencillas.
- Próximo seguimiento.
- Historial de actividades.

## Oportunidades

Vista de pipeline sencilla por etapas:

- Nuevo.
- Contactado.
- Calificado.
- Propuesta.
- Ganado.
- Perdido.

El pipeline no debe confundirse con el estado de un pedido. Una oportunidad puede generar uno o más pedidos.

## Historial del cliente

En la ficha del cliente mostrar, en módulos o pestañas independientes:

- Datos de contacto.
- Prospectos y oportunidades.
- Pedidos.
- Comprobantes.
- Conversaciones WhatsApp.
- Tareas.
- Actividades.

Cada sección carga por endpoint independiente.

---

# 13. WhatsApp en tiempo real

## Integración oficial

Utilizar WhatsApp Business Platform / Cloud API de Meta, no automatización por WhatsApp Web ni librerías que simulen un navegador.

Documentación:
- https://developers.facebook.com/documentation/business-messaging/whatsapp/overview

Requisitos de Meta que se deben revisar al implementar:

- Cuenta de Meta Business.
- WhatsApp Business Account.
- Número habilitado.
- App y permisos correspondientes.
- Token de acceso y configuración de webhooks.
- Plantillas aprobadas para mensajes iniciados por la empresa cuando sean requeridas.
- Ventana de atención y políticas vigentes.
- Tarifas vigentes por categoría/país.

## Funciones del inbox

- Bandeja de conversaciones.
- Mensajes entrantes y salientes.
- Asociación por número con un cliente existente.
- Crear cliente desde conversación si no existe.
- Asignar conversación a vendedor.
- Marcar abierta, pendiente o cerrada.
- Ver historial.
- Enviar texto y, posteriormente, archivos/medios.
- Mostrar estado enviado/entregado/leído si Meta lo informa.
- Vincular conversación a pedido u oportunidad.
- Búsqueda y filtros internos.
- Notificaciones de mensajes nuevos.

## Tiempo real

Preferir broadcasting/WebSockets soportados por Laravel Rust instalado. Validar primero compatibilidad y despliegue.

Si no existe una solución estable:

- Implementar inicialmente polling moderado y configurable.
- Diseñar el frontend y los eventos de dominio para migrar a WebSockets sin rehacer el módulo.
- No crear un servidor websocket adicional sin necesidad.

## Webhooks de Meta

- Endpoint de verificación inicial según protocolo de Meta.
- Endpoint POST de eventos.
- Verificar firma según documentación oficial.
- Persistir evento entrante antes de procesarlo.
- Procesamiento idempotente.
- Responder rápido y procesar tareas pesadas en segundo plano.
- Manejar reintentos y eventos repetidos.
- No enviar mensajes en bucle al procesar mensajes entrantes.
- Proteger tokens y datos de clientes.

La conexión con WhatsApp requiere configuración y aprobación de Meta; Claude no debe fingir una conexión real si no hay credenciales.

---

# 14. Tablero To-do

## Vendedor

- Ver tareas asignadas.
- Ver tareas propias.
- Crear tareas.
- Marcar en progreso/completadas.
- Definir prioridad y vencimiento.
- Añadir comentarios.
- Vincular tarea con cliente, lead, oportunidad o pedido.
- Filtrar por estado y prioridad sin recargar la página.

## Admin y super_admin

- Ver todas las tareas.
- Filtrar por vendedor, estado, prioridad y fecha.
- Crear tareas para otros usuarios.
- Reasignar.
- Ver tareas vencidas y carga de trabajo.
- Consultar historial.

## Dashboard

Tarjetas iniciales:

- Tareas pendientes.
- Tareas vencidas.
- Tareas completadas esta semana.
- Leads nuevos.
- Oportunidades abiertas.
- Pedidos por estado.

Cada widget obtiene su información desde un endpoint independiente.

---

# 15. Panel administrativo

Menú sugerido:

```text
Dashboard
Ventas
  - Pedidos
  - Pagos
  - Comprobantes
  - Entregas
CRM
  - Clientes
  - Prospectos
  - Oportunidades
  - WhatsApp
Catálogo
  - Productos
  - Categorías
  - Inventario
Organización
  - Tareas
  - Usuarios
  - Roles y permisos
Reportes
Configuración
  - Empresa y datos tributarios
  - Pasarela de pago
  - Facturación electrónica
  - WhatsApp
  - Entregas
```

El menú se adapta a permisos. Los endpoints aplican autorización real.

---

# 16. Endpoints sugeridos

Los endpoints son una guía inicial; adaptar el prefijo y estilo a las rutas existentes. Todas las rutas privadas deben ejecutarse bajo un tenant resuelto y validar membresía/permisos. Añadir endpoints de plataforma separados para gestionar tenants; no permitir que el frontend seleccione libremente el tenant operativo.

## Público / ecommerce

```http
GET    /api/store/home
GET    /api/store/categories
GET    /api/store/products
GET    /api/store/products/{slug}
POST   /api/store/cart
GET    /api/store/cart
POST   /api/store/checkout
GET    /api/store/delivery/availability
GET    /api/store/orders/{tracking_code}
```

`GET /api/store/orders/{tracking_code}` debe validar el formato de 16 dígitos, aplicar rate limit y devolver datos públicos mínimos.

## Auth / usuarios

```http
POST   /api/auth/login
POST   /api/auth/logout
GET    /api/auth/me
GET    /api/users
GET    /api/users/options
POST   /api/users
PATCH  /api/users/{id}
```

## Productos

```http
GET    /api/products
GET    /api/products/options
GET    /api/products/stats
POST   /api/products
GET    /api/products/{id}
PATCH  /api/products/{id}
DELETE /api/products/{id}
POST   /api/products/{id}/variants
PATCH  /api/product-variants/{id}
GET    /api/products/{id}/stock-movements
```

## Clientes y CRM

```http
GET    /api/customers
GET    /api/customers/options
GET    /api/customers/stats
POST   /api/customers
GET    /api/customers/{id}
PATCH  /api/customers/{id}
GET    /api/customers/{id}/orders
GET    /api/customers/{id}/activities

GET    /api/leads
POST   /api/leads
PATCH  /api/leads/{id}
POST   /api/leads/{id}/convert

GET    /api/opportunities
POST   /api/opportunities
PATCH  /api/opportunities/{id}
```

## Pedidos, pagos y documentos

```http
GET    /api/orders
GET    /api/orders/stats
POST   /api/orders
GET    /api/orders/{id}
PATCH  /api/orders/{id}/status
GET    /api/orders/{id}/history
GET    /api/orders/{id}/payments
GET    /api/orders/{id}/documents
POST   /api/orders/{id}/documents
POST   /api/orders/{id}/delivery

POST   /api/payments/culqi/create
POST   /api/webhooks/culqi
POST   /api/documents/{id}/resubmit
GET    /api/documents/{id}/download
```

Las rutas de webhook deben tener tratamiento especial y no utilizar autenticación de sesión normal; verificar autenticidad por el mecanismo del proveedor.

## Tareas

```http
GET    /api/tasks/my
GET    /api/tasks/team
GET    /api/tasks/stats
POST   /api/tasks
GET    /api/tasks/{id}
PATCH  /api/tasks/{id}
POST   /api/tasks/{id}/comments
```

`/team` requiere permiso administrativo.

## WhatsApp

```http
GET    /api/conversations
GET    /api/conversations/{id}/messages
POST   /api/conversations/{id}/messages
PATCH  /api/conversations/{id}/assign
PATCH  /api/conversations/{id}/status
GET    /api/whatsapp/webhook
POST   /api/whatsapp/webhook
```

Los endpoints GET/POST de webhook de Meta deben implementar los protocolos de verificación y seguridad exigidos por Meta.

---

# 17. Seguridad y protección de datos

Obligatorio:

- Hash seguro de contraseñas con el mecanismo soportado por el framework.
- Protección CSRF cuando se utilicen cookies/sesiones.
- Validación y autorización backend en todos los endpoints.
- Rate limiting en login, checkout, seguimiento público y webhooks.
- Protección contra SQL injection mediante consultas parametrizadas/ORM.
- Escape de contenido renderizado.
- CORS restrictivo si se separa el frontend.
- HTTPS en producción.
- Secretos solo en variables de entorno/secret manager.
- No exponer errores internos ni stack traces en producción.
- Logs sin contraseñas, tokens, claves privadas, CVV ni documentos completos innecesarios.
- Validar tamaño y tipo real de archivos subidos.
- Control de acceso a XML, PDF y documentos privados.
- Auditoría de acciones sensibles.
- Backups de MySQL y prueba de restauración.
- Política de privacidad, términos y consentimiento para comunicaciones cuando corresponda.
- Retención y eliminación de datos conforme a obligaciones legales aplicables.

---

# 18. Oleadas de desarrollo

No comenzar una oleada nueva hasta que la actual compile y pase sus pruebas.

## Oleada 0 — Auditoría y prueba técnica del framework

Objetivos:

- Inspeccionar `weaboocrm`.
- Confirmar versión exacta de Laravel for Rust.
- Verificar estructura React actual.
- Verificar MySQL con una migración y consulta real.
- Verificar autenticación, sesiones, validación, rutas, testing y build.
- Identificar capacidades reales de colas y broadcasting.
- Crear `.env.example` sin secretos.
- Documentar comandos de desarrollo y pruebas.

Entregables:

- `docs/architecture.md`
- `docs/compatibility.md`
- `docs/development.md`
- Diagnóstico del repositorio.
- Decisiones y limitaciones verificadas.

Pruebas: build backend, check frontend, conexión MySQL, migración de prueba y prueba HTTP mínima.

### Estado Oleada 0 (2026-12-11)

- [x] Repositorio inspeccionado: esqueleto limpio de Laravel for Rust 0.3.0 + Inertia/React. No hay trabajo previo que preservar.
- [x] Versión confirmada: `laravel-rust 0.3.0`, Rust 1.99, Node 22.
- [x] Driver cambiado a `database-mysql`; conexión, migraciones y tests HTTP funcionan.
- [x] Checks: `cargo fmt`, `clippy`, `types:check`, `vp check` y `build` pasan.
- [x] `docs/architecture.md`, `docs/compatibility.md` y `docs/development.md` creados.
- [x] CI migrado de Postgres a MySQL 8.4. `.env.example` actualizado.
- [x] Base de datos: el puerto 3306 era MariaDB 10.4 (XAMPP, `latin1`). Se cambió al MySQL 8.4 nativo (`127.0.0.1:3307`, `utf8mb4`, root sin clave en local). Las 3 pruebas pasan, incluida `tests/database.rs` (ñ, tildes y emojis).
- Decisiones: sin zona horaria global en el framework (UTC + conversión a `America/Lima`); WebSockets en producción sin verificar, así que el inbox empieza con polling; tenancy propia con `tenant_id` y middleware.

## Oleada 1 — Base de aplicación y acceso

- Estructura modular mínima.
- Conexión MySQL.
- Migraciones de usuarios, roles y permisos.
- Login/logout/me.
- Protección de rutas.
- Layout del panel.
- Menú por permisos.
- Componentes de skeleton, error, empty state y paginación reutilizables.

Pruebas: autenticación, autorización, resolución de tenant, membresía, aislamiento entre dos tenants, validación y acceso denegado.

### Estado Oleada 1 (2026-12-11)

- [x] Migraciones: `tenants`, columnas `phone`/`is_active`/`is_platform_admin` en `users`, `memberships` (tenant + usuario + rol, único por par).
- [x] Roles por tenant (`super_admin`, `admin`, `seller`, `delivery_operator`) y permisos definidos en código (`src/models/membership.rs`).
- [x] Login, logout y "me" (usuario, empresa, rol y permisos compartidos en cada página Inertia). Login con límite de 5 intentos/minuto y mensajes en español.
- [x] Resolución de tenant: extractor `Tenancy` (`src/http/tenancy.rs`). La empresa sale solo de las membresías activas del usuario; la sesión solo recuerda cuál está seleccionada. Cambio de empresa en `PUT /panel/empresa-actual`.
- [x] Rutas protegidas (`/panel/*`), layout del panel y menú por permisos.
- [x] Módulo Usuarios: página Inertia + API JSON (`/panel/api/members`) con búsqueda, filtro por rol y paginación sin tocar la URL. Crear miembro, cambiar rol y activar/desactivar.
- [x] Componentes reutilizables: `Skeleton`/`TableSkeleton`/`CardSkeleton`, `EmptyState`, `ErrorState`, `Pagination`, `usePaginatedResource` (cancela respuestas obsoletas) y `useDebouncedValue`.
- [x] 26 pruebas pasan (sesiones, tenancy, miembros, aislamiento entre tenants). Verificado que la prueba de aislamiento falla si se quita el filtro por tenant.
- [x] Probado en el navegador contra MySQL real: login, panel, búsqueda sin recargar, sin errores de consola.
- Pendiente: alta de empresas (registro público o creada por el administrador de plataforma) y panel de plataforma para `is_platform_admin`. **Requiere decisión de negocio.**

Decisiones técnicas:

- **Roles y permisos en código, no en tablas** (`roles`, `permissions`, `user_roles`, `role_permissions` del §7). Los roles del plan son fijos, y así cada permiso se verifica en compilación. Si el negocio pide roles configurables por empresa, se migra a tablas.
- **`super_admin` es un rol dentro de la empresa**, como dice el §6. El administrador de la plataforma SaaS es otra cosa: `users.is_platform_admin`.
- **Un usuario nuevo se crea con correo único en toda la plataforma.** No se adjunta automáticamente un usuario existente de otra empresa, para no exponer cuentas ajenas.
- **Los endpoints JSON del panel usan la sesión web** (cookie + CSRF vía `X-XSRF-TOKEN`), no tokens.
- **Excepción a snake_case en el frontend:** los hooks de React se llaman `useX` (camelCase) porque las reglas de hooks del linter exigen ese prefijo. Componentes en PascalCase. Variables, funciones, props y datos de la API en snake_case.

## Oleada 2 — Catálogo e inventario básico

- Categorías.
- Productos.
- Imágenes.
- Variantes.
- Precio por variante.
- Stock inicial.
- Movimientos de inventario.
- CRUD administrativo con filtros y paginación por endpoint.
- Vista pública del catálogo.

Pruebas: CRUD, variantes, precios, stock, permisos y filtros.

### Estado Oleada 2 (2026-12-11)

- [x] Migraciones: `categories`, `products`, `product_variants`, `product_images`, `inventory_movements`. Todas con `tenant_id`; slugs y SKU únicos por empresa; `CHECK` de precio ≥ 0 y stock ≥ 0 en MySQL.
- [x] Permisos nuevos `view_catalog` (super_admin, admin, seller) y `manage_catalog` (super_admin, admin). El repartidor no ve el catálogo.
- [x] API JSON del panel: categorías (`/panel/api/categories`, `/options`), productos (listado con filtros por búsqueda, categoría y estado; crear, ver, editar), variantes, imágenes y movimientos de stock. Los registros de otra empresa responden 404.
- [x] Stock: solo cambia mediante `InventoryMovement::record` (transacción + `SELECT … FOR UPDATE`). Nunca baja de cero y cada cambio queda en el kardex con autor y saldo. Editar una variante ignora `stock_quantity`.
- [x] Movimientos manuales: entrada, salida y ajuste por conteo. Reserva y liberación quedan para los pedidos (Oleada 4).
- [x] Imágenes en el disco `public` (`storage/app/public/tenants/{empresa}/products/{producto}`), validadas por contenido, hasta 4 MB y 10 por producto. La primera es la principal; al borrar la principal se promueve la siguiente.
- [x] Páginas del panel: Productos (listado), edición de producto (datos, variantes, panel de stock con historial, imágenes) y Categorías. Todas con skeletons, estados vacío/error y filtros sin tocar la URL.
- [x] Tienda pública por empresa en `/tienda/{slug}`: catálogo con categorías y búsqueda, y detalle `/tienda/{slug}/productos/{producto}` con selector de variante, precio final y disponibilidad. Solo muestra productos y variantes activos, fuera de categorías desactivadas.
- [x] Seeder de demo con 3 categorías y 4 productos (uno con tallas y precio propio en XL).
- [x] 47 pruebas pasan. Verificado que la prueba de aislamiento de productos falla si se quita el filtro por empresa.
- [x] Probado en el navegador contra MySQL: crear categoría y producto, rechazo por stock insuficiente, salida de stock con historial en hora de Lima, subida de imagen servida desde `/storage`, tienda pública sin errores de consola.
- Pendiente: carrito y checkout (Oleada 3).

Decisiones técnicas:

- **Todo producto tiene al menos una variante** ("Estándar" se crea sola). El stock vive solo en las variantes; así carrito y pedidos tratan igual a productos con y sin tallas.
- **Precio de la variante opcional:** vacío = usa el precio base del producto. El precio final se calcula siempre en el servidor.
- **El slug se genera al crear y no cambia al renombrar**, para no romper enlaces ya compartidos. Se translitera a ASCII ("Ñandú" → `nandu`).
- **No hay borrado de productos ni categorías:** se desactivan. Así los pedidos futuros conservan su referencia.
- **`quantity` del kardex lleva signo** (+ entra, − sale) y `stock_after` guarda el saldo, para auditar sin recalcular.
- **La tienda pública se identifica por el slug de la empresa en la ruta.** Dominios o subdominios propios por empresa quedan para cuando se definan.

## Oleada 3 — Ecommerce, carrito y checkout

- Landing page.
- Detalle de producto.
- Carrito.
- Checkout.
- Datos de cliente.
- Fecha y horario de entrega.
- Dirección, referencia, coordenadas y enlace Maps.
- Validación de disponibilidad.
- Cálculo de totales en backend.
- Código público de seguimiento de 16 dígitos.

Pruebas: carrito, checkout, cálculo de importes, disponibilidad, generación/colisión del código y privacidad de consulta pública.

### Estado Oleada 3 (2026-12-11)

- [x] Migraciones: `customers` (mínima, única por empresa + tipo + número de documento), `carts`, `cart_items`, `orders`, `order_items` (con snapshots de nombre, variante, SKU y precio), `deliveries`.
- [x] Carrito en servidor por tienda: la sesión guarda un token aleatorio y la tabla solo su hash SHA-256. Caduca a los 7 días sin cambios. Añadir, cambiar cantidad y quitar; el ítem de otro visitante responde 404.
- [x] El carrito muestra siempre el precio y stock actuales y marca problemas ("Agotado", "Solo quedan N", "Ya no está disponible"); con problemas no deja continuar.
- [x] Checkout `POST /tienda/{slug}/api/pedidos`: en una transacción bloquea la empresa (numeración) y cada variante (`FOR UPDATE`, en orden de id), recalcula precios, revalida stock y estado, y compara con el total que vio el cliente (`expected_total`); si difiere, no crea el pedido.
- [x] Datos: boleta (DNI 8 dígitos, CE o pasaporte) o factura (RUC 11 dígitos 10/15/17/20 + razón social). Solo se piden los del comprobante elegido.
- [x] Entrega: fecha entre mañana y +14 días en hora de Lima, horario 09–13 / 14–18 / 18–21, dirección, referencia, distrito, provincia y departamento (Lima por defecto), coordenadas por "Usar mi ubicación" o leídas de un enlace de Google Maps (solo dominios de Google). Paso de revisión antes de confirmar.
- [x] Número de pedido por empresa `P-000001`; cliente reutilizado por documento (no se sobrescriben sus datos desde el formulario público).
- [x] Código de seguimiento: 16 dígitos con `getrandom` (muestreo por rechazo, sin sesgo), se guarda solo su HMAC-SHA256 con `APP_KEY`, se verifica colisión y se muestra una sola vez.
- [x] `/pedido/{codigo}` y `/pedido`: estado, pago, entrega, fecha, distrito y productos. Sin email, teléfono, documento, dirección ni montos. Código inválido, inexistente o de tienda cerrada dan la misma respuesta. Límite de 20 consultas por minuto.
- [x] Límites: carrito 60/min, checkout 10/min.
- [x] Portada de la tienda: banner, destacados (`featured=true`), catálogo, beneficios y pie con enlace a seguimiento. Contador del carrito en el encabezado.
- [x] 63 pruebas pasan. Mutaciones verificadas: sin filtro de empresa al añadir al carrito y sin comparar el total, las pruebas fallan.
- [x] Probado en el navegador contra MySQL: añadir al carrito, revisar, errores de validación del servidor, pedido P-000001 con código, página de seguimiento sin errores de consola.

Decisiones técnicas y pendientes de negocio:

- **Sin reserva de stock todavía.** (Resuelto en la Oleada 4.)
- **Pedido sin pago en línea**: queda `pending_payment` y el cliente ve "te contactaremos para coordinar el pago" hasta integrar Culqi.
- **~~Envío = 0~~ (configurable desde 2026-12-14), IGV desglosado = 0, descuentos = 0.** Los precios se muestran con IGV incluido. Costo de envío por zona, desglose de IGV y descuentos son decisiones de negocio pendientes.
- ~~**Fechas y horarios de entrega fijos en código**~~: hecho, reglas por empresa (ver "Entregas y tienda" abajo). Las tres franjas siguen fijas.
- **Hora en `deliveries` como texto `HH:MM`**, suficiente para franjas.
- **Mapa interactivo no incluido**: sin clave de Google Maps, se ofrece ubicación del navegador o enlace pegado.
- ~~**Portada sin WhatsApp, políticas ni términos**~~: hecho (ver "Entregas y tienda" abajo); el texto de las políticas lo escribe la empresa.
- **Los pedidos aún no se ven en el panel**. (Resuelto en la Oleada 4.)

## Oleada 4 — Pedidos y Culqi

- Modelo de pedidos e historial.
- Reserva/liberación de stock.
- Adaptador Culqi.
- Checkout de prueba.
- Webhooks.
- Idempotencia.
- Estados de pago y pedido.
- Notificaciones iniciales.
- Página pública de seguimiento.

Pruebas: pago exitoso, fallido, expirado, webhook repetido, pago asincrónico, reserva concurrente y manipulación de importe.

No activar pagos reales sin credenciales y validación de extremo a extremo.

### Estado Oleada 4 (2026-12-12)

- [x] Migraciones: `orders.reservation_expires_at`, `order_status_history`, `payments` (`provider_payment_id` único), `payment_webhook_events` (único por proveedor + id de evento). Movimientos de inventario con referencia al pedido.
- [x] Reserva de stock al confirmar el pedido (movimiento `reservation` con referencia `order`). La liberación devuelve solo lo que el libro de inventario dice que el pedido aún retiene (pedidos anteriores a esta oleada no inflan el stock).
- [x] Historial de estados con autor y comentario. Transiciones del personal: pendiente → cancelado; pagado → en preparación → listo → en camino → entregado (la entrega se marca "en camino"/"entregada" a la par). Nadie marca "pagado" a mano; un pedido pagado no se cancela (necesita reembolso).
- [x] Adaptador Culqi (`src/payments/culqi.rs`): `POST /v2/charges` con importe en céntimos calculado en el servidor, `GET /v2/charges/{id}` para confirmar. 201 = pagado, 200 = requiere autenticación 3DS (se trata como no pagado), otro = rechazado con el mensaje de Culqi, sin respuesta = "en proceso". Se guarda la respuesta sin datos de tarjeta.
- [x] Llaves: `CULQI_PUBLIC_KEY`, `CULQI_SECRET_KEY`; las `live` solo funcionan con `CULQI_LIVE_ENABLED=true`. Sin llaves, la tienda sigue con "te contactaremos para coordinar el pago" y los pedidos no vencen.
- [x] Pago `POST /tienda/{slug}/api/pedidos/{id}/pagos` (10/min): solo la sesión que hizo el pedido y solo tokens `tkn_`/`ype_`; rechaza pedidos pagados, vencidos o con cobro en curso. Botón "Pagar con tarjeta o Yape" con Culqi Checkout Custom en la confirmación del pedido.
- [x] Webhook `POST /api/webhooks/culqi` (300/min): Culqi no documenta firma, así que el evento es solo un aviso; se consulta el cargo a Culqi con la llave secreta y solo eso mueve el pedido. Idempotente por id de evento y por id de cargo; compara importe y moneda; un fallo responde 503 para que Culqi reintente.
- [x] Vencimiento: tarea programada `expire-unpaid-orders` cada minuto cancela pedidos impagos tras 30 minutos (no los que tienen cobro en curso) y libera el stock.
- [x] Correos: "Recibimos tu pedido" (con código de seguimiento) y "Pago confirmado", encolados.
- [x] Panel: `/panel/pedidos` (búsqueda, filtros por estado y pago, paginado, skeletons) y `/panel/pedidos/{id}` (productos, entrega, pagos, cliente, historial, cambio de estado). Permisos `view_orders` (admin y vendedor) y `manage_orders` (admin).
- [x] 81 pruebas pasan: pago exitoso, rechazado y reintento, 3DS, sin respuesta + webhook repetido, webhook falso e importe menor, vencimiento, última unidad concurrente, pagar pedido ajeno, llaves live bloqueadas, permisos y aislamiento entre empresas. Mutaciones verificadas (sin comparar importe, sin verificar sesión del comprador): las pruebas fallan.
- [x] Probado en el navegador: listado y detalle del panel sin errores de consola. El pago real con Culqi no se probó: faltan llaves de prueba.

Pendiente de validar con credenciales / decisiones:

- **Prueba de extremo a extremo con llaves `pk_test_`/`sk_test_`**: confirmar el formato del importe, las respuestas reales y el sobre del webhook antes de cualquier llave live.
- **3DS, PagoEfectivo y cuotas** (órdenes de Culqi) no implementados.
- **Llaves por plataforma** (una cuenta Culqi para todas las tiendas). Si cada empresa cobra con su propia cuenta, se moverán a la configuración de la empresa.
- **Pagos fuera de línea** (transferencia, efectivo contra entrega): hoy el personal no puede marcarlos como pagados.
- **Reembolsos**: un cobro duplicado o sobre un pedido cancelado queda anotado en el historial para revisión manual.
- **Reserva de 30 minutos** fija en código.

## Oleada 5 — Clientes y CRM

- Clientes.
- Leads.
- Oportunidades.
- Asignación a vendedores.
- Historial de actividades.
- Conversión lead → cliente.
- Ficha de cliente con pestañas independientes.
- Dashboard CRM básico.

Pruebas: duplicados, asignaciones, permisos, conversión y carga parcial de secciones.

### Estado Oleada 5 (2026-12-12)

- [x] Migraciones: `leads` (con datos de contacto propios hasta convertirse), `sales_opportunities`, `customer_activities` (de un prospecto, de un cliente o de ambos tras la conversión).
- [x] Permisos: `view_crm` (vendedor, admin, super_admin) y `manage_crm` (admin, super_admin). Un vendedor solo ve y trabaja lo asignado a él; lo que registra queda a su nombre y no puede reasignarlo. Un registro ajeno responde 404. Solo se asigna a miembros activos de la empresa con acceso al CRM.
- [x] Clientes: listado con documento parcialmente oculto, teléfono, correo, origen, vendedor, última actividad, pedidos pagados y total comprado; búsqueda y filtros por origen y vendedor. Alta manual (único por tipo y número de documento, con validación de DNI/CE/pasaporte/RUC), edición y reasignación. El documento no se edita.
- [x] Ficha del cliente con pestañas que cargan cada una su endpoint: Datos, Prospectos y oportunidades, Pedidos y Actividades.
- [x] Prospectos: alta (teléfono o correo obligatorio), estados nuevo/contactado/calificado/descartado, valor estimado, próximo seguimiento (filtro "seguimientos pendientes"), origen (web, WhatsApp, referido, redes, campaña, manual).
- [x] Conversión prospecto → cliente: pide el documento; si ya existe un cliente con ese documento se vincula sin cambiar sus datos (un vendedor no puede tomar así el cliente de otro). Las actividades del prospecto pasan a la ficha del cliente; opcionalmente crea la oportunidad. No se puede convertir dos veces.
- [x] Oportunidades: pipeline por etapas (Nuevo → Ganado/Perdido), cada columna carga por separado; cambio de etapa desde la tarjeta; `closed_at` al ganar/perder y se limpia al reabrir.
- [x] Actividades: llamada, WhatsApp, correo, reunión, visita, nota; con autor y fecha (no futura).
- [x] Dashboard con widgets independientes: prospectos (nuevos 7 días, seguimientos vencidos, abiertos), oportunidades (abiertas y ganadas del mes con montos) y pedidos en curso por estado; cada uno respeta lo que el usuario puede ver.
- [x] 90 pruebas pasan. Mutaciones verificadas (sin restricción por vendedor, sin control al convertir con documento ajeno): las pruebas fallan.
- [x] Probado en el navegador: dashboard, alta de prospecto, actividad, conversión, pestañas de la ficha, pipeline y listado de clientes sin errores de consola.

Decisiones técnicas y pendientes de negocio:

- **Un cliente siempre tiene documento.** Quien aún no lo da se registra como prospecto. Si se prefieren clientes sin documento, hay que cambiar la tabla.
- **Etapas y estados fijos en código**, no configurables por empresa todavía.
- **Los clientes de la tienda en línea quedan sin asignar**: solo un administrador los ve hasta que los asigne. ¿Asignación automática (por turnos o a un vendedor fijo)?
- ~~**Formulario de captura en la landing**~~: hecho (ver "Entregas y tienda" abajo).
- **Oportunidad ↔ pedido** sin vincular aún: el panel no crea pedidos manuales.
- Conversaciones de WhatsApp, comprobantes y tareas se sumarán a la ficha en sus oleadas.

## Oleada 6 — Tareas To-do

- CRUD de tareas.
- Asignaciones.
- Prioridades y vencimientos.
- Comentarios.
- Historial.
- Vista vendedor.
- Vista administrativa global.
- Indicadores y filtros.

Pruebas: visibilidad por rol, asignación, cambios de estado, vencimientos y filtros.

### Estado Oleada 6 (2026-12-12)

- [x] Migraciones: `tasks` (estado, prioridad, responsable, creador, vencimiento, completada, vínculo opcional), `task_comments`, `task_activity_logs` (acción + JSON con antes/después).
- [x] Permisos: `view_tasks` (todos los roles, incluido el repartidor) y `manage_tasks` (admin, super_admin). Cada uno ve las tareas que creó o le asignaron; los administradores ven todas, crean para otros y reasignan. Una tarea ajena responde 404.
- [x] El responsable avanza el estado y comenta; editar título, detalle, prioridad o vencimiento y eliminar es solo para quien la creó o un administrador. Solo se asigna a miembros activos de la empresa.
- [x] Vínculo con cliente, prospecto, oportunidad o pedido: solo con registros que el creador puede ver (mismo criterio del CRM; pedidos requieren `view_orders`).
- [x] Historial: creación, cambios de estado, reasignación (con nombres), prioridad, vencimiento, edición y comentarios. "Hecha" fija `completed_at`; reabrirla lo limpia.
- [x] Tablero `/panel/tareas`: columnas por estado (canceladas opcional), cada una con su propia petición; filtros por alcance (asignadas/creadas por mí), prioridad, vencimiento (vencidas, hoy, próximos 7 días, sin fecha), búsqueda y responsable. Contadores (pendientes, vencidas, completadas esta semana) y carga de trabajo por persona para administradores.
- [x] Ficha de tarea con edición, cambio de estado, comentarios, historial y borrado con confirmación en dos pasos. Pestaña "Tareas" en la ficha del cliente y widget en el dashboard.
- [x] 95 pruebas pasan. Mutaciones verificadas (sin restricción de visibilidad, sin control de vínculos): las pruebas fallan.
- [x] Probado en el navegador: alta con vencimiento en hora de Lima, contadores y carga de trabajo, mover de columna, comentario, historial y tarea desde la ficha del cliente, sin errores de consola.

Decisiones y pendientes:

- **Sin notificaciones** al asignar o al vencer (correo o en el panel). ¿Se quieren?
- La semana de "completadas esta semana" empieza el lunes (hora de Lima).
- ~~Vincular tareas desde prospectos y pedidos~~: hecho. Desde la tarjeta de oportunidad aún no (el tablero es angosto); se hace desde la ficha del cliente.

## Oleada 7 — Facturación electrónica y remisión

- Definir proveedor compatible con SUNAT.
- Configuración de empresa.
- Boleta y factura.
- Integración de emisión.
- XML/PDF/CDR.
- Consulta de estado.
- Reintentos idempotentes.
- Guía de remisión si corresponde.
- Documento interno de despacho/remisión.
- Vista de documentos dentro del pedido.

Pruebas: validaciones fiscales, numeración concurrente, aceptación, rechazo, timeout, reintento y no duplicación.

No habilitar emisión de producción hasta que el negocio/proveedor confirme configuración tributaria y credenciales.

### Estado Oleada 7 — parte sin proveedor (2026-12-12)

- [x] Migraciones: `company_settings` (una por empresa), `document_series` (serie y siguiente correlativo por tipo), `sales_documents` (número único por empresa/tipo/serie/correlativo, snapshot JSON de emisor/receptor/líneas, columnas SUNAT y de anulación).
- [x] Permiso `manage_company` (admin, super_admin). Página `/panel/empresa`: razón social, nombre comercial, RUC validado con dígito verificador, domicilio fiscal, ubigeo, régimen, tasa de IGV (por defecto 18, a confirmar con el contador), proveedor "pendiente".
- [x] Series con formato SUNAT: facturas F###, boletas B###, guías T###; serie interna de 1 a 4 caracteres. Se activan/desactivan, el correlativo nunca retrocede; se puede fijar el primer número al crearla.
- [x] Nota interna de despacho desde el pedido (pagado y no cancelado): número tomado con bloqueo de la serie, idempotente (reintentar devuelve la misma nota), anulación con motivo y autor que conserva el número. Vista imprimible `/panel/documentos/{id}` con la leyenda de que no es comprobante ni guía.
- [x] Boleta, factura y guía electrónica rechazan la emisión hasta integrar el proveedor.
- [x] 101 pruebas pasan. Nota: el cliente de pruebas parece atender las peticiones simultáneas en serie, así que la prueba de numeración concurrente comprueba la secuencia y que la base rechaza números repetidos (índice único), no la carrera en sí.
- [x] Probado en el navegador: RUC inválido rechazado, datos y serie guardados, sección "Documentos" en el pedido.

Pendiente de decisiones del negocio: proveedor OSE/PSE y credenciales de prueba, régimen e IGV confirmados por el contador, series reales, si se emitirán guías de remisión, y si la boleta/factura se emite automáticamente al pagar o manualmente.

### Estado Oleada 7 — Nubefact (2026-12-12)

Decisión del negocio: proveedor **Nubefact**, con boleta, factura y guía de remisión; emisión manual desde el pedido.

- [x] Formato tomado de los archivos oficiales de Nubefact (ejemplos JSON y muestra PHP): POST a la RUTA con `Authorization: Token token="…"`; operaciones `generar_comprobante`, `consultar_comprobante`, `generar_guia`, `consultar_guia`; respuesta con `errors` o con `aceptada_por_sunat`, `enlace`, `sunat_*` y los ZIP en base64.
- [x] RUTA y TOKEN por empresa (`/panel/empresa`), TOKEN cifrado con la clave de la app y nunca devuelto. Mientras `NUBEFACT_PRODUCTION_ENABLED=false` solo se acepta `demo.nubefact.com`.
- [x] Boleta (pedido con boleta) y factura (pedido con factura y RUC; no en Nuevo RUS). Precios con IGV incluido: valor e IGV por línea con la tasa de la empresa; el envío va como servicio (ZZ). Un pedido tiene una sola boleta o factura vigente.
- [x] Guía de remisión remitente, motivo venta: transporte privado (conductor, licencia, placa) o público (RUC y razón social del transportista), peso, bultos, fecha de inicio, ubigeo y dirección de partida (domicilio fiscal) y de llegada.
- [x] Estados: pendiente, aceptado (solo si Nubefact dice `aceptada_por_sunat`), rechazado (códigos SUNAT 2000–3999, libera el pedido para un nuevo comprobante con otro número), error (se corrige y se reintenta). Sin respuesta queda pendiente y el programador consulta cada 5 minutos. Reintentar consulta primero y reenvía con la misma serie y número: nunca duplica.
- [x] XML, PDF y CDR guardados en disco privado cuando Nubefact los envía; descarga con permiso; enlace a la representación de Nubefact.
- [x] 108 pruebas pasan (7 nuevas con Nubefact simulado; mutaciones sobre aceptación y reintento detectadas).

Pendiente:

- Probar contra la cuenta demo real de Nubefact (falta la RUTA y el TOKEN de demo). El formato de respuesta de las guías y de un rechazo no está documentado en los ejemplos: se verificará con la cuenta demo.
- ~~Anulaciones y notas de crédito~~: hechas (ver "Correcciones de comprobantes" abajo).
- El IGV se calcula sobre precios que ya lo incluyen; los productos exonerados o inafectos no se distinguen todavía.
- El régimen tributario lo define el contador; con Nuevo RUS no se emiten facturas.

### Estado Oleada 9 — Reportes, auditoría y endurecimiento (2026-12-12)

La Oleada 8 (WhatsApp) espera la cuenta de WhatsApp Business de Meta; se adelantó la 9.

- [x] Reportes (`/panel/reportes`, permiso `view_reports`, solo administradores): resumen (ventas cobradas, pedidos pagados, ticket promedio, clientes nuevos, pedidos por estado), ventas por día con días en cero, productos más vendidos y mejores clientes. Cada tarjeta tiene su propio endpoint. Venta = pedido con pago confirmado, por fecha del pedido en hora de Lima. Periodo validado, máximo un año.
- [x] Dashboard: tarjeta "Ventas cobradas" (hoy y mes) solo para quien ve reportes; el vendedor sigue viendo solo lo suyo.
- [x] Auditoría (`audit_logs` por empresa, `/panel/auditoria`, permiso `view_audit_log`): cambio de estado de pedido, pago confirmado por Culqi, emisión y anulación de documentos, alta, cambio de rol y activación de usuarios, movimientos de stock, reasignaciones (tareas, prospectos, clientes, oportunidades), datos tributarios y credenciales de Nubefact (nunca el TOKEN, solo si cambió). Guarda usuario e IP; listado paginado con filtros.
- [x] Índices nuevos para reportes: pedidos (empresa, estado de pago, fecha), (empresa, fecha); clientes y prospectos (empresa, fecha).
- [x] Paginación: todos los listados limitan `per_page` a 100 (un valor mayor vuelve al valor por defecto).
- [x] Revisión de seguridad: login con límite de 5 intentos por minuto, cabeceras de seguridad y CSRF del framework, archivos de SUNAT en disco privado con permiso, imágenes validadas (tipo y 4 MB), webhooks y tienda con límites de peticiones. Nuevo: `TRUSTED_PROXIES` para que la IP real llegue al login y a la auditoría detrás de nginx.
- [x] Respaldos: `scripts/backup.sh` (MySQL consistente + `storage/app`, rotación) y `scripts/restore.sh` (no sobrescribe una base con datos). Probados en local: respaldo y restauración con las 35 tablas y los mismos conteos.
- [x] Guía de despliegue: `docs/deployment.md` (compilación, variables, systemd, cola, cron del scheduler, nginx/HTTPS, Culqi y Nubefact a producción, respaldos y lista de verificación).
- [x] 113 pruebas pasan (5 nuevas); mutaciones sobre el filtro de pagados y la acción auditada detectadas. Clippy, lint y build limpios. Probado en el navegador: reportes con datos, tooltip del gráfico, dashboard y auditoría sin errores de consola.

Pendiente:

- ~~Exportar reportes a Excel/CSV~~: hecho (CSV de ventas cobradas).
- Política de retención de la auditoría (hoy se conserva todo): decisión del negocio.

### Correcciones de comprobantes y exportación (2026-12-12)

- [x] Comunicación de baja de boletas y facturas aceptadas: `generar_anulacion` y `consultar_anulacion` según los ejemplos oficiales de Nubefact. El comprobante solo queda anulado cuando Nubefact dice que SUNAT aceptó la baja; mientras tanto sigue vigente y el programador consulta cada 5 minutos. Baja rechazada o con error se muestra con el mensaje y se puede reintentar.
- [x] Nota de crédito electrónica (tipo 3) por el total: motivos 01 anulación de la operación, 02 error en el RUC (solo facturas) y 06 devolución total, con `documento_que_se_modifica_*` como en el ejemplo oficial. Serie propia que empieza con B (corrige boletas) o F (corrige facturas). Una por comprobante; libera el pedido para emitir uno nuevo.
- [x] Solo se corrige un comprobante aceptado por SUNAT; nunca baja y nota de crédito a la vez. Ambas acciones quedan en la auditoría.
- [x] Exportación CSV de ventas cobradas del periodo (`/panel/api/reports/sales-export`), con BOM para Excel y celdas que empiezan con `=`, `+`, `-` o `@` neutralizadas.
- [x] 117 pruebas pasan (4 nuevas); mutaciones sobre "solo aceptados" y "la nota libera el pedido" detectadas.

Pendiente:

- Verificar con la cuenta demo de Nubefact el formato de la respuesta de `generar_anulacion`/`consultar_anulacion` (los ejemplos solo muestran la petición).
- Plazos de SUNAT para la baja: no se validan en el sistema; Nubefact/SUNAT rechazan la baja fuera de plazo y se ofrece la nota de crédito.
- Notas de crédito parciales (descuentos, devolución por ítem) y notas de débito.

## Oleada 8 — WhatsApp Inbox

- Configuración de Meta.
- Webhook de verificación y recepción.
- Persistencia de mensajes.
- Asociación de clientes.
- Inbox.
- Asignación de conversaciones.
- Envío de mensajes.
- Estados de entrega.
- Actualización en tiempo real o polling temporal.
- Vinculación con pedidos y oportunidades.

Pruebas: firma, webhook repetido, mensajes entrantes/salientes, errores de proveedor, asignación y permisos.

### Estado Oleada 8 — WhatsApp sin credenciales reales (2026-12-13)

Hecha con la documentación oficial de la WhatsApp Cloud API (webhooks, firma, envío y estados) y Meta simulado en las pruebas. Falta probarla con una cuenta real de Meta.

- [x] Tablas `whatsapp_accounts` (una por empresa; token cifrado con `APP_KEY`), `conversations`, `whatsapp_messages` y `whatsapp_webhook_events` (global, como los eventos de Culqi).
- [x] Configuración: `WHATSAPP_APP_SECRET` y `WHATSAPP_VERIFY_TOKEN` en el servidor (son de la app de Meta, compartidos por todas las tiendas) y `WHATSAPP_GRAPH_VERSION` (v27.0, la del ejemplo oficial). Cada tienda guarda su Phone number ID y token en `/panel/configuracion/whatsapp` (permiso `manage_company`). Un número no se puede conectar a dos empresas. El token nunca se muestra ni llega a la auditoría.
- [x] Webhook `/api/whatsapp/webhook`: GET responde `hub.challenge` solo con el verify token correcto; POST exige `X-Hub-Signature-256` (HMAC-SHA256 del cuerpo exacto con el App Secret, comparación en tiempo constante). El aviso se guarda antes de procesarse; uno repetido (mismo cuerpo) no se reprocesa y uno fallido responde 503 para que Meta lo reintente. El número (`phone_number_id`) decide la tienda.
- [x] Mensajes entrantes: una conversación por contacto y número; cada mensaje se guarda una vez (por su `wamid`). Texto completo; fotos, videos y documentos con su texto; los archivos aún no se descargan. Si exactamente un cliente tiene ese teléfono o WhatsApp, se vincula solo.
- [x] Estados de entrega (enviado, entregado, leído, fallido) solo avanzan: un aviso tardío no retrocede el estado y un fallo guarda el motivo de Meta.
- [x] Respuestas de texto dentro de las 24 horas desde el último mensaje del cliente; fuera de ellas se bloquea (las plantillas no están hechas). Si Meta rechaza o no responde, el mensaje queda como "No enviado" con el motivo. Nunca se responde solo.
- [x] Visibilidad: con `view_crm`, el vendedor ve las conversaciones suyas y las sin asignar; al responder una sin asignar, la toma. `manage_crm` ve todas y reasigna (queda en la auditoría). Estados abierta, pendiente y cerrada; un mensaje nuevo la reabre. Vinculación con cliente, pedido y oportunidad, validada por empresa y cartera.
- [x] Inbox `/panel/whatsapp`: lista con filtros (estado, mías o sin asignar, vendedor, búsqueda), historial con "Ver mensajes anteriores", marca de leídos, respuesta y vínculos. Contador de no leídos en el menú.
- [x] Tiempo real: polling (lista cada 10 s, conversación abierta cada 5 s, menú cada 30 s, solo con la pestaña visible). El broadcasting del framework necesita un servidor Reverb aparte; se dejó para después, como pide la sección 13.
- [x] 134 pruebas pasan (13 de integración y 4 unitarias nuevas). Mutaciones detectadas: firma ignorada, estados que retroceden y vendedor que ve conversaciones ajenas. Clippy, lint y build limpios. Probado en el navegador con avisos firmados locales: configuración, inbox, vínculo automático con el cliente y llegada de mensajes por polling, sin errores de consola (los datos de prueba se borraron después).

Pendiente:

- Probar con la cuenta real de Meta: verificación del webhook, recepción, envío y estados.
- Plantillas aprobadas para escribir fuera de las 24 horas y para mensajes que inicia la tienda.
- ~~Descargar y mostrar fotos, audios y documentos~~: hecho (ver abajo). Falta enviar archivos.
- ~~Mostrar las conversaciones en la ficha del cliente~~: hecho (ver abajo).
- Contactos que Meta identifica solo por BSUID, sin número: hoy se ignoran.
- WebSockets (Reverb) en lugar de polling, si se decide desplegar ese servidor.
- Retención de mensajes y avisos guardados: decisión del negocio, junto con la de la auditoría.

### Cliente desde la conversación y pestaña WhatsApp (2026-12-13)

- [x] "Registrar como cliente" en una conversación sin cliente: documento, nombres (precargados con el nombre del perfil de WhatsApp) y correo opcional. El cliente queda con el WhatsApp del contacto, origen WhatsApp, y se vincula a la conversación en la misma transacción. Responsable: el vendedor que lo registra, o quien atiende la conversación si lo registra un administrador. No se registra si la conversación ya tiene cliente (bloqueo de fila contra dos clics) ni con un documento repetido.
- [x] Ficha del cliente: pestaña "WhatsApp" con sus conversaciones (endpoint propio, paginado); cada una abre el inbox en esa conversación (`/panel/whatsapp?conversation=ID`, enlace directo, no filtro).
- [x] 135 pruebas pasan (1 nueva); mutaciones detectadas: registrar sobre una conversación ya vinculada y cliente del vendedor sin dueño. Clippy, lint y build limpios. Probado en el navegador con un aviso firmado local: enlace directo, registro, vínculo y pestaña del cliente sin errores de consola (datos de prueba borrados).


### Archivos de WhatsApp (2026-12-14)

La documentación de Meta no cargaba (error 500); el flujo se confirmó con los extractos oficiales que da el buscador y los tipos del SDK oficial de WhatsApp: `GET /{versión}/{media_id}?phone_number_id=…` con el token devuelve `url`, `mime_type`, `sha256`, `file_size` e `id`; la `url` dura 5 minutos y se descarga con el mismo token; Meta guarda el archivo 7 días.

- [x] Al llegar una foto, audio, video, documento o sticker se guardan su id, tipo y nombre de archivo, y queda "pendiente".
- [x] El programador (`download-whatsapp-media`, cada minuto, 20 por vez) descarga los pendientes al disco privado (`whatsapp/{empresa}/{conversación}/{mensaje}.ext`). Hasta 5 intentos; después, o si pesa más de 100 MB, queda "no se pudo descargar" con el motivo de Meta.
- [x] `/panel/api/whatsapp-messages/{id}/media` sirve el archivo solo a quien puede ver la conversación (misma empresa y cartera). Tipos con extensión conocida; el resto se entrega sin tipo ejecutable y con `nosniff`.
- [x] Inbox: la foto y el sticker se ven en la conversación (clic para abrir), el audio y el video con reproductor, y el documento como enlace con su nombre. Mientras se descarga dice "descargando…"; si falla, el motivo.
- [x] 137 pruebas pasan (2 nuevas, con Meta y el disco simulados); mutaciones detectadas: archivo servido a otra empresa y descarga que nunca se abandona. Probado en el navegador con archivos locales: foto, PDF y aviso de fallo, sin errores de consola (datos de prueba borrados).

Pendiente:

- Enviar archivos desde el panel.
- Verificar con la cuenta real de Meta la descarga (cabeceras y redirecciones de la URL del archivo).
- Política de retención de los archivos, junto con la de mensajes y auditoría.

### Entregas y tienda (2026-12-14)

- [x] Permiso `view_deliveries` (super_admin, admin, repartidor). Página `/panel/entregas` con tarjetas pensadas para el celular: fecha y franja, quién recibe (teléfono con enlace para llamar), dirección, referencia, enlace al mapa, productos, nota del cliente y última novedad. Filtros por fecha (hoy por defecto), estado y repartidor, sin tocar la URL.
- [x] Solo aparecen pedidos pagados (de pagado a entregado). El repartidor ve únicamente las entregas que le asignan; quien gestiona pedidos ve todas, asigna repartidor y reprograma fecha y franja (queda en la auditoría como "Entrega programada").
- [x] El repartidor informa: "Salí a entregar" (pedido listo → en camino), "Entregado" (→ entregado) y "No se pudo entregar" con motivo obligatorio (el pedido vuelve a "listo para entrega" para reprogramarlo; el motivo queda en el historial).
- [x] Dashboard: tarjeta "Entregas de hoy" por estado, solo lo propio para el repartidor.
- [x] Reglas de entrega por empresa (`delivery_settings`, botón "Reglas de entrega" para quien administra la empresa): anticipación mínima, hasta cuántos días adelante, días sin entregas, pedidos por franja (cupo) y costo de envío con envío gratis desde un monto. Sin reglas guardadas se mantiene lo anterior (mañana a +14 días, sin cupo, envío 0).
- [x] Checkout: fechas según las reglas, franjas llenas deshabilitadas ("completo", consulta `/tienda/{slug}/api/horarios-de-entrega`), envío y total mostrados; el servidor recalcula el envío y revisa el cupo bajo el bloqueo de la tienda, así que el total cobrado por Culqi y el comprobante (envío como servicio) coinciden.
- [x] Perfil público de la tienda (`store_profiles`, tarjeta "Tienda en línea" en `/panel/empresa`): teléfono, correo, WhatsApp (enlace wa.me), dirección, horario, términos y política de privacidad. Pie de la tienda con razón social y RUC (de los datos tributarios), contacto y enlaces a `/tienda/{slug}/terminos` y `/privacidad` (404 si están vacíos).
- [x] Formulario "¿Buscas algo que no ves aquí?" en el catálogo: nombre, teléfono o correo, mensaje y aceptación obligatoria del uso de datos. Crea un prospecto "Consulta web" con origen web, sin asignar. Límite de 5 por minuto y campo trampa contra bots.
- [x] Tareas vinculadas desde la ficha del prospecto y del pedido (además del cliente).
- [x] 144 pruebas pasan (8 nuevas). Mutaciones detectadas: repartidor viendo entregas ajenas, salida sin pedido listo, campo trampa, cupo por franja y envío gratis.
- [x] Probado en el navegador: reglas guardadas, domingo excluido, envío S/ 10 sumado, franja llena deshabilitada, programación, flujo completo del repartidor (salir, no se pudo, salir, entregado), pie con WhatsApp, contacto con validaciones y prospecto creado, tareas en el pedido. Sin errores de consola. Datos de prueba borrados.

Pendiente:

- Decidir costo de envío por distrito o zona (hoy es uno solo para toda la tienda) y si las franjas deben ser configurables.
- Texto real de términos y política de privacidad (Ley 29733): lo redacta la empresa o su asesor legal.
- Avisar al vendedor cuando entra un prospecto web (hoy solo lo ve un administrador hasta asignarlo).

## Oleada 9 — Dashboard, reportes y endurecimiento

- Dashboard administrativo.
- Dashboard vendedor.
- Reportes de ventas/pedidos/clientes.
- Auditoría.
- Optimización de índices.
- Paginación y límites.
- Revisión de seguridad.
- Backups y restauración.
- Documentación de despliegue.
- Pruebas de regresión.

---

# 19. Pruebas: política por oleada

Las pruebas se crean al terminar cada oleada, no se dejan todas para el final.

Para cada oleada:

1. Pruebas unitarias de reglas de negocio.
2. Pruebas de integración de base de datos.
3. Pruebas HTTP de endpoints.
4. Pruebas de permisos.
5. Pruebas de estados de error y casos límite.
6. Pruebas de componentes o interacción frontend donde sea útil.
7. Ejecutar regresión de las oleadas anteriores.

Usar las herramientas oficiales del proyecto. No asumir PHPUnit/Pest ni librerías de React específicas sin verificar compatibilidad.

Las integraciones externas deben probarse con mocks/fakes en tests y con sandbox en pruebas manuales. No hacer llamadas reales a producción desde tests.

---

# 20. Rendimiento y consultas

- Índices para campos de búsqueda y relaciones usadas en filtros.
- Paginación desde MySQL, nunca cargar todos los registros.
- Limitar `per_page` con máximo configurable.
- Evitar N+1.
- Seleccionar solo columnas necesarias.
- Separar endpoints de estadísticas y opciones.
- Cachear únicamente datos adecuados y definir invalidación.
- Procesar emisión, notificaciones y sincronizaciones lentas en segundo plano si las colas están disponibles.
- Imágenes optimizadas y storage externo/local según entorno.
- No cachear datos privados entre usuarios sin segmentación.
- Añadir logs de duración en operaciones críticas sin registrar datos sensibles.

---

# 21. Configuración y despliegue

Crear y mantener:

- `.env.example`
- Instrucciones de instalación.
- Instrucciones para MySQL.
- Comandos de migración.
- Comandos de build.
- Comandos de test.
- Configuración de storage.
- Configuración de colas si se utilizan.
- Configuración de HTTPS y dominio.
- Configuración de webhooks con URLs públicas.
- Procedimiento de backup y restauración.
- Guía para pasar Culqi de test a live.
- Guía para configurar proveedor SUNAT y Meta.

Variables orientativas:

```env
APP_ENV=local
APP_URL=http://localhost:8000
APP_TIMEZONE=America/Lima

DB_CONNECTION=mysql
DATABASE_URL=

CULQI_PUBLIC_KEY=
CULQI_SECRET_KEY=
CULQI_ENVIRONMENT=test

GOOGLE_MAPS_API_KEY=

WHATSAPP_ACCESS_TOKEN=
WHATSAPP_PHONE_NUMBER_ID=
WHATSAPP_BUSINESS_ACCOUNT_ID=
WHATSAPP_APP_SECRET=
WHATSAPP_VERIFY_TOKEN=

SUNAT_PROVIDER=
SUNAT_API_URL=
SUNAT_API_TOKEN=
```

Los nombres definitivos deben coincidir con la configuración real que se implemente. No poner secretos de ejemplo que parezcan válidos.

---

# 22. Criterios de aceptación generales

El sistema se considera funcional cuando:

- Un administrador puede iniciar sesión y gestionar usuarios según permisos.
- Puede crear productos, categorías, variantes y stock.
- Un comprador puede navegar el catálogo y seleccionar una variante.
- Puede añadir productos al carrito.
- Puede elegir fecha, horario y ubicación exacta con referencia y mapa/enlace.
- Puede completar el checkout.
- El backend calcula importes y valida stock.
- Se genera un código aleatorio de 16 dígitos para consultar el pedido.
- El pago se confirma mediante webhook verificado, no por la redirección del navegador.
- El pedido conserva snapshots de productos, precios y datos de entrega.
- El administrador puede consultar pagos y documentos desde el pedido.
- Se puede emitir boleta/factura mediante proveedor integrado y consultar su estado.
- El CRM permite registrar clientes, prospectos y oportunidades.
- Los vendedores pueden gestionar sus tareas.
- Los administradores pueden ver todas las tareas.
- El inbox puede recibir y enviar mensajes usando la API oficial de WhatsApp.
- Las tablas, filtros, paginación y estadísticas actualizan solo el módulo correspondiente.
- Los módulos muestran skeletons durante la carga.
- Los permisos se verifican en backend.
- Las pruebas de todas las oleadas pasan.

---

# 23. Orden inmediato de trabajo para Claude

Empieza exclusivamente por la **Oleada 0**.

No desarrolles todavía ecommerce, pagos, facturación ni WhatsApp.

Primero entrega:

1. Diagnóstico de la estructura actual de `weaboocrm`.
2. Versión exacta y características verificadas de Laravel for Rust.
3. Confirmación práctica de MySQL.
4. Estado del frontend React.
5. Comandos reales para ejecutar, compilar y probar.
6. Riesgos de compatibilidad y dependencias.
7. Propuesta de estructura modular adaptada al repositorio.
8. Archivos de documentación de la Oleada 0.

Después de completar la Oleada 0, ejecuta sus pruebas y presenta un resumen. Continúa con la Oleada 1 únicamente cuando la base técnica esté verificada.

**Prioridad absoluta:** mantener el proyecto pequeño, consistente, seguro y fácil de evolucionar. No agregar funcionalidades fuera del alcance sin justificar su necesidad.
