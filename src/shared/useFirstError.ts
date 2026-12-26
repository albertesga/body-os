import { useEffect, type RefObject } from "react";

/** After a save that fails, takes the user to the first field with a problem: the button is
 * always in view, and the field can be far above it. */
export function useFirstError(root: RefObject<HTMLElement | null>, error: unknown) {
  useEffect(() => {
    if (!error) return;
    const field = root.current?.querySelector<HTMLElement>('[aria-invalid="true"], .field-error');
    if (field?.matches("input, select, textarea")) field.focus();
    else field?.scrollIntoView?.({ block: "center" });
  }, [root, error]);
}
