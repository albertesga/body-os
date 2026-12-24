import { useState } from "react";
import { photoUrl } from "./media";

/** The photo of a dish, always next to its name. Without one, the name on the colour of the
 * module takes its place. */
export function DishPhoto(props: { file: string | null | undefined; name: string; eager?: boolean }) {
  const [failed, setFailed] = useState<string>();
  const { file } = props;
  if (!file || failed === file)
    return (
      <span className="dish dish-name" aria-hidden="true">
        {props.name}
      </span>
    );
  return <img className="dish" src={photoUrl(file)} alt="" loading={props.eager ? undefined : "lazy"} decoding="async" onError={() => setFailed(file)} />;
}
