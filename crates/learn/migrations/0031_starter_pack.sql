-- Ruta de inicio: módulos del paquete incluido importados y orden de la ruta por tarjeta.
-- Append-only: una tarjeta importada nunca se reescribe al cambiar la versión del paquete.
CREATE TABLE starter_pack_import (
  id           INTEGER PRIMARY KEY,
  pack_id      TEXT NOT NULL,
  pack_version TEXT NOT NULL,
  domain_id    TEXT NOT NULL REFERENCES learning_domain (id),
  module_key   TEXT NOT NULL,
  import_id    INTEGER NOT NULL REFERENCES knowledge_import (id),
  imported_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
CREATE INDEX starter_pack_import_module ON starter_pack_import (pack_id, domain_id, module_key);

CREATE TABLE starter_pack_item (
  item_id         INTEGER NOT NULL REFERENCES knowledge_item (id),
  pack_id         TEXT NOT NULL,
  domain_id       TEXT NOT NULL REFERENCES learning_domain (id),
  module_key      TEXT NOT NULL,
  module_order    INTEGER NOT NULL CHECK (module_order >= 1),
  card_order      INTEGER NOT NULL CHECK (card_order >= 1),
  uid             TEXT NOT NULL,
  linked_existing INTEGER NOT NULL DEFAULT 0 CHECK (linked_existing IN (0, 1)),
  created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
  PRIMARY KEY (item_id, pack_id)
) STRICT;
CREATE UNIQUE INDEX starter_pack_item_uid ON starter_pack_item (pack_id, uid);
CREATE INDEX starter_pack_item_order ON starter_pack_item (domain_id, module_order, card_order);

CREATE TRIGGER starter_pack_import_no_update BEFORE UPDATE ON starter_pack_import
BEGIN SELECT RAISE(ABORT, 'starter_pack_import is immutable'); END;
CREATE TRIGGER starter_pack_import_no_delete BEFORE DELETE ON starter_pack_import
BEGIN SELECT RAISE(ABORT, 'starter_pack_import is immutable'); END;
CREATE TRIGGER starter_pack_item_no_update BEFORE UPDATE ON starter_pack_item
BEGIN SELECT RAISE(ABORT, 'starter_pack_item is immutable'); END;
CREATE TRIGGER starter_pack_item_no_delete BEFORE DELETE ON starter_pack_item
BEGIN SELECT RAISE(ABORT, 'starter_pack_item is immutable'); END;
