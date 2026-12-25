import type { RecipeLine } from "../../ipc/bindings/RecipeLine";
import { amountText } from "./labels";

/** What goes in the dish. While cooking, each one can be ticked as it comes out. */
export function Ingredients(props: { list: RecipeLine[]; ticks?: { on: number[]; onChange: (on: number[]) => void } }) {
  const { ticks } = props;
  return (
    <ul className="ingredients">
      {props.list.map((x, i) => {
        const on = ticks?.on.includes(i) ?? false;
        const line = (
          <>
            <span>{x.name}</span>
            <span>{amountText(x.amount, x.unit)}</span>
          </>
        );
        return (
          <li key={i}>
            {ticks ? (
              <label>
                <input type="checkbox" checked={on} onChange={() => ticks.onChange(on ? ticks.on.filter((k) => k !== i) : [...ticks.on, i])} />
                {line}
              </label>
            ) : (
              line
            )}
          </li>
        );
      })}
    </ul>
  );
}
