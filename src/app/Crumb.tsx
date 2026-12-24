/** Way back from a screen that lives inside a destination ("‹ Progreso"). */
export function Crumb(props: { to: string; onBack: () => void }) {
  return (
    <p className="crumb">
      <button type="button" className="btn-text" onClick={props.onBack}>
        ‹ {props.to}
      </button>
    </p>
  );
}
