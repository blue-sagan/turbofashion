PRAGMA foreign_keys=ON;
CREATE TABLE users(id TEXT PRIMARY KEY,email TEXT NOT NULL UNIQUE COLLATE NOCASE,password_hash TEXT NOT NULL,role TEXT NOT NULL CHECK(role IN('admin','staff')),verified_at TEXT,active INTEGER NOT NULL DEFAULT 1,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE sessions(id TEXT PRIMARY KEY,user_id TEXT NOT NULL REFERENCES users(id),token_hash TEXT NOT NULL UNIQUE,expires_at TEXT NOT NULL,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE email_tokens(id TEXT PRIMARY KEY,user_id TEXT NOT NULL REFERENCES users(id),token_hash TEXT NOT NULL UNIQUE,purpose TEXT NOT NULL CHECK(purpose IN('verify','reset')),expires_at TEXT NOT NULL,consumed_at TEXT);
CREATE TABLE categories(id TEXT PRIMARY KEY,name TEXT NOT NULL UNIQUE);
CREATE TABLE products(id TEXT PRIMARY KEY,category_id TEXT REFERENCES categories(id),name TEXT NOT NULL,description TEXT,image_key TEXT,active INTEGER NOT NULL DEFAULT 1,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE product_variants(id TEXT PRIMARY KEY,product_id TEXT NOT NULL REFERENCES products(id),sku TEXT NOT NULL UNIQUE,size TEXT,colour TEXT,price_minor INTEGER NOT NULL CHECK(price_minor>=0),quantity INTEGER NOT NULL DEFAULT 0 CHECK(quantity>=0),low_stock_threshold INTEGER NOT NULL DEFAULT 5 CHECK(low_stock_threshold>=0),active INTEGER NOT NULL DEFAULT 1,UNIQUE(product_id,size,colour));
CREATE TABLE customers(id TEXT PRIMARY KEY,name TEXT NOT NULL,email TEXT,phone TEXT,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE sales(id TEXT PRIMARY KEY,receipt_number TEXT NOT NULL UNIQUE,idempotency_key TEXT NOT NULL UNIQUE,customer_id TEXT REFERENCES customers(id),staff_id TEXT NOT NULL REFERENCES users(id),subtotal_minor INTEGER NOT NULL CHECK(subtotal_minor>=0),discount_minor INTEGER NOT NULL CHECK(discount_minor>=0),total_minor INTEGER NOT NULL CHECK(total_minor>=0),payment_method TEXT NOT NULL CHECK(payment_method IN('cash','card','mobile_money','other')),currency TEXT NOT NULL DEFAULT 'KES',created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE TABLE sale_items(id TEXT PRIMARY KEY,sale_id TEXT NOT NULL REFERENCES sales(id),variant_id TEXT NOT NULL REFERENCES product_variants(id),product_name TEXT NOT NULL,sku TEXT NOT NULL,size TEXT,colour TEXT,quantity INTEGER NOT NULL CHECK(quantity>0),unit_price_minor INTEGER NOT NULL CHECK(unit_price_minor>=0),discount_minor INTEGER NOT NULL CHECK(discount_minor>=0),line_total_minor INTEGER NOT NULL CHECK(line_total_minor>=0));
CREATE TABLE inventory_movements(id TEXT PRIMARY KEY,variant_id TEXT NOT NULL REFERENCES product_variants(id),quantity_delta INTEGER NOT NULL CHECK(quantity_delta!=0),reason TEXT NOT NULL CHECK(length(trim(reason))>0),actor_id TEXT NOT NULL REFERENCES users(id),reference_type TEXT,reference_id TEXT,created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP);
CREATE INDEX sessions_user_idx ON sessions(user_id);
CREATE INDEX variants_product_idx ON product_variants(product_id);
CREATE INDEX sales_created_idx ON sales(created_at);
CREATE INDEX items_sale_idx ON sale_items(sale_id);
CREATE INDEX movements_variant_idx ON inventory_movements(variant_id);
CREATE TRIGGER movement_validate BEFORE INSERT ON inventory_movements BEGIN
 SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM product_variants WHERE id=NEW.variant_id AND active=1) THEN RAISE(ABORT,'Variant not found or inactive') END;
 SELECT CASE WHEN (SELECT quantity+NEW.quantity_delta FROM product_variants WHERE id=NEW.variant_id)<0 THEN RAISE(ABORT,'Insufficient stock') END;
END;
CREATE TRIGGER movement_apply AFTER INSERT ON inventory_movements BEGIN UPDATE product_variants SET quantity=quantity+NEW.quantity_delta WHERE id=NEW.variant_id; END;
CREATE TRIGGER sale_item_movement AFTER INSERT ON sale_items BEGIN
 INSERT INTO inventory_movements(id,variant_id,quantity_delta,reason,actor_id,reference_type,reference_id)
 SELECT 'sale-movement-'||NEW.id,NEW.variant_id,-NEW.quantity,'Sale',staff_id,'sale',NEW.sale_id FROM sales WHERE id=NEW.sale_id;
END;