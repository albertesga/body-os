## 1. Contenido

- [x] 1.1 Esquema `clip` y `tutorial` en el catálogo con validación y tests en Rust
- [x] 1.2 Ocho clips procesados y acreditados, con test de existencia y tamaño
- [x] 1.3 Tutoriales revisados con oEmbed para los ejercicios del catálogo, con lista de los que quedan sin vídeo

## 2. Reproductor

- [x] 2.1 Servidor puente en Rust con tests de ruta, método, Host e id desconocido
- [x] 2.2 Comandos, CSP y migración 0014 con el interruptor, con tests
- [x] 2.3 Clip y "Ver tutorial" en Hoy, sesión y ficha, con error y navegador, con tests
- [x] 2.4 Créditos de vídeo en Ajustes, con test

## 3. Verificación

- [x] 3.1 Checks del proyecto, `spec-verifier` y `tauri-security-reviewer`

> Nota de verificación: el reproductor de tutoriales y los clips NO se han probado en un Mac. Queda
> pendiente hacerlo con `npm run tauri dev` y con un build, porque el contenedor de desarrollo no
> puede. No figura como tarea porque depende de una prueba manual fuera del repositorio.
