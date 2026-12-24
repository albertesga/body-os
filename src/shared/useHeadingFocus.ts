import { useEffect, useRef } from "react";

/** Moves the focus to the title when a screen changes its content in place: the button that
 * asked for it goes away and would take the focus with it. The first render does nothing. */
export function useHeadingFocus(view: string) {
  const title = useRef<HTMLHeadingElement>(null);
  const last = useRef(view);
  useEffect(() => {
    if (last.current !== view) title.current?.focus();
    last.current = view;
  }, [view]);
  return title;
}
