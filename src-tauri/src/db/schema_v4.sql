-- CarniGest · Migración 4: permisos por módulo y limpieza de formas de pago
-- Los permisos son una lista de secciones de navegación por usuario.
-- `users` y `settings` son siempre ADMIN_ONLY (solo se muestran al ADMIN).

ALTER TABLE users ADD COLUMN nav_sections TEXT NOT NULL DEFAULT '[]';

UPDATE users SET nav_sections = '["dashboard","pos","cash","products","stock","purchases","suppliers","customers","invoices","expenses","reports","traceability","users","settings","audit","backup","verifactu"]'
WHERE role = 'ADMIN';

UPDATE users SET nav_sections = '["dashboard","pos","cash","products","stock","purchases","suppliers","customers","invoices","expenses","reports","traceability"]'
WHERE role = 'ENCARGADO';

UPDATE users SET nav_sections = '["dashboard","pos","cash","stock","customers","traceability"]'
WHERE role = 'CAJERO';

-- Transferencia y cuenta de cliente dejan de ser formas de pago del TPV.
DELETE FROM payment_methods WHERE code IN ('TRANSFER', 'CUSTOMER_ACCOUNT');
