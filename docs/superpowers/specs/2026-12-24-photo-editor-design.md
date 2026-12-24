# photo_editor - diseño

Estado: **pendiente de aprobación**. Fecha: 2026-12-24.

## Para qué

Preparar fotos para portarretratos e imprimirlas, de forma reutilizable. Reemplaza a un prototipo local en Python, que queda intacto hasta que `photo_editor` haga lo mismo.

## Objetivos

- Backend en Rust; frontend en React + TypeScript estricto + Tailwind (con pnpm).
- Varios tamaños de portarretrato.
- Uso por pantalla y por comandos.
- Modular y con tests: sumar un efecto, un tamaño o cambiar un modelo no obliga a tocar el resto.
- Poder pasar a servicios separados (opción B) sin reescribir el núcleo.

No objetivos ahora: varios usuarios, login, nube, cola externa.
Anti-objetivos: cambiar caras o cuerpos; agregar adornos; subir fotos a terceros; sobrescribir archivos.

## Alternativas consideradas

| Opción | A favor | En contra |
|---|---|---|
| **A. Un programa Rust modular** (elegida) | Simple de correr y mantener | Un solo proceso: un trabajo a la vez |
| B. Pantalla, API y worker separados | Varios usuarios, escala horizontal | Más piezas sin necesidad hoy |
| C. Escritorio con Tauri | Sin Docker, doble clic | Empaquetar modelos es más trabajo |

Elegida A, con una condición: tiene que poder evolucionar a B.

## Arquitectura

Workspace de Cargo, dependencias siempre hacia `core`:

```
crates/core     dominio: tamaños, recorte, receta, hoja, puertos (traits). Sin IO
crates/imaging  pasos de imagen (nitidez, luz, bruma, desenfoque, PDF)
crates/models   adaptadores ONNX: recorte de personas y borrado de objetos
crates/storage  adaptador de disco
crates/api      servidor HTTP (axum), sirve el build de React
crates/cli      comandos
web/            React + Vite + Tailwind
```

Patrones:

- **Puertos y adaptadores:** `Segmenter`, `Inpainter`, `PhotoStore`, `JobRunner` son traits en `core`.
- **Strategy + pipeline:** cada efecto implementa `Step`. Una **receta** (lista de pasos con parámetros, en JSON) es la misma para pantalla y comandos.
- **Trabajos desde el día uno:** la API crea un trabajo y la pantalla consulta su estado, aunque hoy corra en el mismo proceso.

### Camino a B

Cambiar `JobRunner` en memoria por uno con cola, agregar el binario `worker`, poner `PhotoStore` en almacenamiento compartido y separar contenedores. `core`, `imaging`, `models` y la pantalla no cambian. Varios usuarios además necesita login y permisos, que no están en este diseño.

## Funciones

Paridad con la app actual: modos normal, natural y entero; fondo desenfocado; luz, bruma, contraluz, nitidez; marcar persona, "no es persona", mesa/frente, atenuar, borrar objeto y centro; ver recorte (máscara); guardar en la carpeta de salida sin sobrescribir.

Nuevo:

- **Tamaños** en `frame-sizes.toml`: 10x15, 13x18, 15x20 y medida libre. Orientación vertical u horizontal. Siempre 300 dpi y sRGB, sin estirar.
- **Hoja de impresión:** PDF carta (215,9 x 279,4 mm), elegís fotos y copias. Acomoda rotando fotos enteras, 3 mm de separación, margen configurable (5 mm), marcas de corte fuera de las fotos e índice de qué lleva cada hoja. Nunca achica una foto; si no entra, avisa. Con 10x15 da 3 por hoja.
- **Fotos ya terminadas en la hoja:** la orientación sale de la imagen. Si la proporción no coincide con el tamaño pedido, no estira ni recorta sola: avisa y pide recortar primero.
- **Excepción a los 300 dpi:** el modo natural guarda el recorte en su tamaño original (sin remuestrear) con los dpi que correspondan; la hoja lo lleva al tamaño físico pedido.

## Modelos

Los mismos de hoy, corridos desde Rust con ONNX Runtime (crate `ort`): BiRefNet portrait y LaMa (descarga fijada por checksum, incluida en la imagen Docker).

**Riesgo:** el recorte hoy usa `rembg`; hay que reproducir su preparación de la imagen y puede salir distinto. Criterio: comparar máscaras con la versión Python sobre las mismas fotos y aprobar el resultado a ojo. Primero se hace una prueba corta de este punto.

## Seguridad y errores

Solo `127.0.0.1`; validar Host y tipo de contenido; rutas confinadas a la carpeta de fotos; límite de tamaño; nombres validados; errores genéricos al usuario y detalle en el log sin datos personales.

## Tests

TDD. Unitarios en `core`; imágenes de referencia en `imaging` con modelos falsos; integración de API y comandos; Vitest + Testing Library en `web`; un flujo de punta a punta con Playwright. Cobertura mínima 80 %. Ninguna foto personal en el repo.

## Orden de construcción

1. `core` + tamaños + hoja PDF por comando (sirve ya para imprimir fotos ya terminadas).
2. Prueba de los modelos en Rust.
3. Pasos de imagen y comandos.
4. API y pantalla React.
5. Comparar con la app actual y retirarla.

## Repositorio

Repo de GitHub público `photo_editor`; cambios por pull request. `.gitignore` deja afuera fotos, modelos y logs.

## Decisiones por defecto (corregibles)

Tamaños y margen por defecto, hoja primero en el orden, `axum`, `ort`, receta en JSON, solo papel carta.
