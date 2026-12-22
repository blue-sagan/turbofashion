CREATE TRIGGER IF NOT EXISTS sales_validate_totals
BEFORE INSERT ON sales
BEGIN
 SELECT CASE
  WHEN NEW.discount_minor > NEW.subtotal_minor
    OR NEW.total_minor != NEW.subtotal_minor - NEW.discount_minor
  THEN RAISE(ABORT, 'Invalid sale totals')
 END;
END;

CREATE TRIGGER IF NOT EXISTS sale_items_validate_totals
BEFORE INSERT ON sale_items
BEGIN
 SELECT CASE
  WHEN NEW.discount_minor > NEW.quantity * NEW.unit_price_minor
    OR NEW.line_total_minor != NEW.quantity * NEW.unit_price_minor - NEW.discount_minor
  THEN RAISE(ABORT, 'Invalid sale item totals')
 END;
END;

CREATE TRIGGER IF NOT EXISTS inventory_movements_immutable_update
BEFORE UPDATE ON inventory_movements
BEGIN
 SELECT RAISE(ABORT, 'Inventory movements are immutable');
END;

CREATE TRIGGER IF NOT EXISTS inventory_movements_immutable_delete
BEFORE DELETE ON inventory_movements
BEGIN
 SELECT RAISE(ABORT, 'Inventory movements are immutable');
END;

CREATE TRIGGER IF NOT EXISTS sale_items_immutable_update
BEFORE UPDATE ON sale_items
BEGIN
 SELECT RAISE(ABORT, 'Sale items are immutable');
END;

CREATE TRIGGER IF NOT EXISTS sale_items_immutable_delete
BEFORE DELETE ON sale_items
BEGIN
 SELECT RAISE(ABORT, 'Sale items are immutable');
END;

CREATE TRIGGER IF NOT EXISTS sales_immutable_update
BEFORE UPDATE ON sales
BEGIN
 SELECT RAISE(ABORT, 'Sales are immutable');
END;

CREATE TRIGGER IF NOT EXISTS sales_immutable_delete
BEFORE DELETE ON sales
BEGIN
 SELECT RAISE(ABORT, 'Sales are immutable');
END;
