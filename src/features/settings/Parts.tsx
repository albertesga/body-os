import { useState, type ReactNode } from "react";
import { Picks } from "../../shared/bits";

/** The settings of a module in parts, one in sight at a time. All of them stay in place, so that
 * what is being written in one is there on the way back; another `version` reads them again. */
export function Parts<T extends string>(props: { label: string; version: number; parts: { id: T; label: string; body: ReactNode }[] }) {
  const [shown, setShown] = useState(props.parts[0]?.id ?? null);
  return (
    <>
      <Picks label={props.label} value={shown} onChange={setShown} options={props.parts} />
      {props.parts.map((p) => (
        <div key={`${p.id}-${props.version}`} className="settings-part" hidden={shown !== p.id}>
          {p.body}
        </div>
      ))}
    </>
  );
}
