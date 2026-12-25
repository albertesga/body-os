// Author, licence and origin of every photo and video of the recipes. The two lists are the
// ones the app is built with, and they are only loaded here.
import { useMemo } from "react";
import { Fold } from "../../shared/Fold";
import { useLoad } from "../../shared/useLoad";

type Credit = { id: string; title: string; author: string; license: string; licenseUrl?: string | null; sourceUrl: string };

const load = async (): Promise<{ photos: Credit[]; videos: Credit[] }> => {
  const [photos, videos] = await Promise.all([import("../../../crates/food/resources/recipes/photos.json"), import("../../../crates/food/resources/recipes/videos.json")]);
  return { photos: Object.entries(photos.default).map(([id, p]) => ({ id, ...p })), videos: videos.default.videos };
};

/** Authors in order, each with everything of theirs. */
function byAuthor(list: Credit[]): [string, Credit[]][] {
  const groups = new Map<string, Credit[]>();
  for (const c of list) groups.set(c.author, [...(groups.get(c.author) ?? []), c]);
  return [...groups].sort(([a], [b]) => a.localeCompare(b, "es"));
}

export function RecipeCredits() {
  const { data, error } = useLoad(load);
  const lists = useMemo(() => data && [{ title: "Fotos", list: data.photos }, { title: "Vídeos", list: data.videos }], [data]);
  return (
    <>
      <h2>Fotos y vídeos de las recetas</h2>
      <p className="muted small">
        Son de terceros, con licencia abierta o de dominio público. Las fotos enseñan un plato parecido y los vídeos, una técnica parecida; están recortados y los vídeos no llevan sonido. Las versiones recortadas se distribuyen con la misma licencia que el original.
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          No se han podido leer los créditos.
        </p>
      )}
      {lists?.map(({ title, list }) => (
        <Fold key={title} summary={`${title} (${list.length})`}>
          <ul className="recipe-credits">
            {byAuthor(list).map(([author, works]) => (
              <li key={author}>
                <strong>{author}</strong>
                {works.map((w) => (
                  <p key={w.id} className="small">
                    «{w.title}», {w.license}
                    {w.licenseUrl && ` (${w.licenseUrl})`}. {w.sourceUrl}
                  </p>
                ))}
              </li>
            ))}
          </ul>
        </Fold>
      ))}
    </>
  );
}
