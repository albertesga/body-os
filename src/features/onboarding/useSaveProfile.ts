import { useState } from "react";
import { api, isAppError } from "../../ipc/api";
import type { UserProfile } from "../../ipc/bindings/UserProfile";
import { RUST_FIELD_TO_FORM, toInput, validateAll, type FieldErrors, type ProfileForm, type StepId } from "./form";

type Failure = { step?: StepId; errors: FieldErrors; message?: string };

/** Validates the whole form, saves it in one command and maps Rust errors back to fields. */
export function useSaveProfile() {
  const [saving, setSaving] = useState(false);

  async function save(form: ProfileForm): Promise<{ ok: true; profile: UserProfile } | ({ ok: false } & Failure)> {
    const invalid = validateAll(form);
    if (invalid) return { ok: false, ...invalid };
    setSaving(true);
    try {
      const profile = await api.saveUserProfile(toInput(form));
      return { ok: true, profile };
    } catch (e) {
      if (isAppError(e) && e.kind === "validation" && e.field && RUST_FIELD_TO_FORM[e.field]) {
        const { field, step } = RUST_FIELD_TO_FORM[e.field]!;
        return { ok: false, step, errors: { [field]: e.message } };
      }
      const message = isAppError(e) ? e.message : "No se ha podido guardar.";
      return { ok: false, errors: {}, message: `${message} Tus datos siguen aquí: puedes reintentar.` };
    } finally {
      setSaving(false);
    }
  }

  return { save, saving };
}
