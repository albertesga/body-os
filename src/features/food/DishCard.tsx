import type { ReactNode } from "react";
import { DishPhoto } from "./DishPhoto";

/** A recipe in a gallery: photo, name and one line. */
export function DishCard(props: { name: string; photo: string | null; note: string; tag?: ReactNode; disabled?: boolean; onClick: () => void }) {
  return (
    <button type="button" className="dish-card" disabled={props.disabled} onClick={props.onClick}>
      <span className="dish-pic">
        <DishPhoto file={props.photo} name={props.name} />
        {props.tag && <span className="badge">{props.tag}</span>}
      </span>
      <span className="dish-title">{props.name}</span> <small>{props.note}</small>
    </button>
  );
}
