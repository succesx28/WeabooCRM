export type MovementType = 'in' | 'out' | 'adjustment' | 'reservation' | 'release';

export type StatusFilter = 'active' | 'inactive';

export interface Category {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    is_active: boolean;
    products_count: number;
}

export interface CategoryOption {
    id: number;
    name: string;
    is_active: boolean;
}

export interface ProductListItem {
    id: number;
    name: string;
    slug: string;
    sku: string | null;
    category: { id: number; name: string } | null;
    base_price: string;
    is_active: boolean;
    is_featured: boolean;
    variants_count: number;
    stock_total: number;
    image_url: string | null;
    updated_at: string;
}

export interface VariantAttribute {
    name: string;
    value: string;
}

export interface Variant {
    id: number;
    name: string;
    sku: string | null;
    price: string | null;
    final_price: string;
    stock_quantity: number;
    attributes: VariantAttribute[];
    is_active: boolean;
}

export interface ProductImage {
    id: number;
    url: string;
    variant_id: number | null;
    sort_order: number;
    is_primary: boolean;
}

export interface ProductDetail {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    category_id: number | null;
    base_price: string;
    sku: string | null;
    is_active: boolean;
    is_featured: boolean;
    variants: Variant[];
    images: ProductImage[];
}

export interface Movement {
    id: number;
    movement_type: MovementType;
    quantity: number;
    stock_after: number;
    notes: string | null;
    reference_type: string | null;
    reference_id: number | null;
    author_name: string | null;
    created_at: string;
}
