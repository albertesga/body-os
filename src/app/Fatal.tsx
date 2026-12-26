import { api } from "../ipc/api";
import { RestorePage } from "../features/copies/RestorePage";
import { useLoad } from "../shared/useLoad";

/** Plan OS cannot open the data of Cuerpo. If a copy would solve it, it is offered here: there is
 * no other screen to get to. */
export function Fatal({ message, onRestored }: { message: string; onRestored: () => void }) {
  const { data } = useLoad(api.getFullCopies);
  const offered = data?.can_restore ? data : undefined;
  return (
    <RestorePage
      title="No se puede abrir Plan OS"
      intro={
        <>
          <p role="alert">{message}</p>
          {offered && (
            <>
              <h2>Volver a una copia</h2>
              <p>Los datos que no se abren no se borran: se quedan en la carpeta de la app con otro nombre.</p>
            </>
          )}
        </>
      }
      info={offered}
      onRestored={onRestored}
    />
  );
}
