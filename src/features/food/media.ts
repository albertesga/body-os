// Photos of the dishes travel with the app (public/recipe-photos), so nothing is loaded from
// the network.
export const photoUrl = (file: string) => `/recipe-photos/${file}`;

/** Videos are embedded in the app and served by its own protocol, because WebKit only plays
 * video that answers byte ranges. The browser preview reads them from the repo. */
const VIDEO_BASE: string = import.meta.env.VITE_RECIPE_VIDEO_BASE ?? "bodyos-media://localhost/recipe/";

export const videoUrl = (file: string) => VIDEO_BASE + file;
export const posterUrl = (file: string) => `/recipe-videos/${file.replace(/\.mp4$/, ".jpg")}`;
