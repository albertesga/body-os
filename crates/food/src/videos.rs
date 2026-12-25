//! Vídeos de técnicas de cocina, incrustados en el binario: la app los sirve por su protocolo, que
//! responde a peticiones por rangos (WebKit no reproduce de otra forma). Créditos en
//! `data/recipes/videos/ATTRIBUTION.md` y en la ficha de cada receta.

macro_rules! videos {
    ($($file:literal),* $(,)?) => {
        &[$((
            $file,
            include_bytes!(concat!("../../../data/recipes/videos/", $file)),
        )),*]
    };
}

const VIDEOS: &[(&str, &[u8])] = videos![
    "banh-mi.mp4",
    "bean-tostadas.mp4",
    "chicken-rice.mp4",
    "fruit-smoothie.mp4",
    "green-smoothie.mp4",
    "grilled-chicken.mp4",
    "guacamole.mp4",
    "miso-soup.mp4",
    "pumpkin-soup.mp4",
    "quinoa-salad.mp4",
    "roast-eggplant-slices.mp4",
    "roasted-eggplant.mp4",
    "salad-slowmo.mp4",
    "scrambled-eggs.mp4",
    "slice-beef.mp4",
    "stuffed-eggplant.mp4",
    "stuffed-peppers.mp4",
    "sweet-potato.mp4",
    "tofu-oven.mp4",
    "tomato-salad.mp4",
    "white-fish-oven.mp4",
    "zucchini-oven.mp4",
];

/// Contenido de un vídeo del recetario por el nombre de su fichero.
pub fn find(file: &str) -> Option<&'static [u8]> {
    VIDEOS.iter().find(|(f, _)| *f == file).map(|(_, b)| *b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::recipes::catalog;
    use std::collections::BTreeSet;

    #[test]
    fn incluye_los_del_recetario_y_ninguno_mas() {
        let used: BTreeSet<&str> = catalog()
            .unwrap()
            .videos
            .values()
            .map(|v| v.file.as_str())
            .collect();
        let embedded: BTreeSet<&str> = VIDEOS.iter().map(|(f, _)| *f).collect();
        assert_eq!(used, embedded);
        assert!(VIDEOS.iter().all(|(_, b)| &b[4..8] == b"ftyp"));
        assert!(find("../ATTRIBUTION.md").is_none());
    }
}
