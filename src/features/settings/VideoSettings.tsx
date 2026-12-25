import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AppPreferences } from "../../ipc/bindings/AppPreferences";

/** Switch for the only thing the app can load from the internet: the YouTube videos. */
export function VideoSettings() {
  const [prefs, setPrefs] = useState<AppPreferences>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.getAppPreferences().then(setPrefs, (e) => setError(errorMessage(e)));
  }, []);
  const save = async (online_videos: boolean) => {
    try {
      setPrefs(await api.saveAppPreferences({ online_videos }));
      setError(undefined);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <section className="sheet video-settings" aria-labelledby="video-settings-title">
      <h2 id="video-settings-title">Vídeos de internet</h2>
      {prefs && (
        <label className="check">
          <input type="checkbox" checked={prefs.online_videos} onChange={(e) => void save(e.target.checked)} />
          <span>Ofrecer tutoriales y documentales de YouTube</span>
        </label>
      )}
      <p className="muted small">
        Solo se conecta cuando pulsas para ver uno. Entonces YouTube recibe tu dirección IP y el vídeo que ves; tus datos de Plan OS no salen de este equipo.
        Los clips cortos vienen con la app y funcionan sin conexión.
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
