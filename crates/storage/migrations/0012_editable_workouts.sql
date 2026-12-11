-- 0012_editable_workouts: closed workout sessions become editable and deletable,
-- but only through an explicit edit or delete of the record (spec workout-history,
-- "Editar/Eliminar un entrenamiento registrado"). That operation inserts the session id
-- into workout_record_unlock inside its own transaction and removes it before
-- committing; every other write on a closed session is still refused by the triggers
-- below (same as 0004 plus the unlock condition). A closed session never changes status
-- again. `edited_at` marks the last edit (UTC ISO 8601). Reversible by dropping the new
-- triggers and table, recreating the 0004 triggers and setting user_version back to 11
-- (edited_at is ignored).

CREATE TABLE workout_record_unlock (
    session_id INTEGER PRIMARY KEY
) STRICT;

ALTER TABLE workout_session ADD COLUMN edited_at TEXT NULL;

DROP TRIGGER workout_session_closed_update;
DROP TRIGGER workout_session_closed_delete;
DROP TRIGGER workout_exercise_closed_insert;
DROP TRIGGER workout_exercise_closed_update;
DROP TRIGGER workout_exercise_closed_delete;
DROP TRIGGER workout_set_closed_insert;
DROP TRIGGER workout_set_closed_update;
DROP TRIGGER workout_set_closed_delete;
DROP TRIGGER progression_decision_closed_insert;
DROP TRIGGER progression_decision_closed_update;
DROP TRIGGER progression_decision_closed_delete;

-- Closed sessions stay read-only except inside an explicit edit or delete.
CREATE TRIGGER workout_session_closed_update BEFORE UPDATE ON workout_session
WHEN OLD.status <> 'in-progress'
  AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u WHERE u.session_id = OLD.id)
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_session_closed_delete BEFORE DELETE ON workout_session
WHEN OLD.status <> 'in-progress'
  AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u WHERE u.session_id = OLD.id)
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_exercise_closed_insert BEFORE INSERT ON workout_exercise
WHEN ((SELECT status FROM workout_session WHERE id = NEW.session_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u WHERE u.session_id = NEW.session_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_exercise_closed_update BEFORE UPDATE ON workout_exercise
WHEN ((SELECT status FROM workout_session WHERE id = OLD.session_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u WHERE u.session_id = OLD.session_id))
  OR ((SELECT status FROM workout_session WHERE id = NEW.session_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u WHERE u.session_id = NEW.session_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_exercise_closed_delete BEFORE DELETE ON workout_exercise
WHEN ((SELECT status FROM workout_session WHERE id = OLD.session_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u WHERE u.session_id = OLD.session_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_set_closed_insert BEFORE INSERT ON workout_set
WHEN ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = NEW.workout_exercise_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_set_closed_update BEFORE UPDATE ON workout_set
WHEN ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = OLD.workout_exercise_id))
  OR ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = NEW.workout_exercise_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_set_closed_delete BEFORE DELETE ON workout_set
WHEN ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = OLD.workout_exercise_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER progression_decision_closed_insert BEFORE INSERT ON progression_decision
WHEN ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = NEW.workout_exercise_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER progression_decision_closed_update BEFORE UPDATE ON progression_decision
WHEN ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = OLD.workout_exercise_id))
  OR ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = NEW.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = NEW.workout_exercise_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER progression_decision_closed_delete BEFORE DELETE ON progression_decision
WHEN ((SELECT s.status FROM workout_session s JOIN workout_exercise e ON e.session_id = s.id
      WHERE e.id = OLD.workout_exercise_id) <> 'in-progress'
      AND NOT EXISTS (SELECT 1 FROM workout_record_unlock u JOIN workout_exercise e ON e.session_id = u.session_id
      WHERE e.id = OLD.workout_exercise_id))
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;

CREATE TRIGGER workout_session_no_reopen BEFORE UPDATE OF status ON workout_session
WHEN OLD.status <> 'in-progress' AND NEW.status <> OLD.status
BEGIN SELECT RAISE(ABORT, 'workout session is closed'); END;
