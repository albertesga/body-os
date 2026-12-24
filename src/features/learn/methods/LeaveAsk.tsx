/** Asked before closing something written that is not saved. */
export function LeaveAsk({ onStay, onLeave }: { onStay: () => void; onLeave: () => void }) {
  return (
    <div role="alertdialog" aria-label="Salir sin guardar" className="fb">
      <p>Lo que has escrito no está guardado.</p>
      <div className="row">
        <button type="button" autoFocus className="btn btn-primary" onClick={onStay}>
          Seguir aquí
        </button>
        <button type="button" className="btn" onClick={onLeave}>
          Salir sin guardar
        </button>
      </div>
    </div>
  );
}
