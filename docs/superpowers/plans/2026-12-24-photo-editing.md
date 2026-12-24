# Photo Editing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Un comando `edit` que hace en Rust lo mismo que el prototipo en Python: recorte al portarretrato, fondo, correcciones de tono y borrado de objetos.

**Architecture:** `core` define la receta, la geometría y los puertos `Segmenter` e `Inpainter`; `imaging` implementa cada efecto como un paso; `models` implementa los puertos con ONNX Runtime; `cli` arma la receta desde opciones o un archivo JSON.

**Tech Stack:** lo de la etapa 1 más `serde_json`, `imageproc` (polígonos, componentes conexas), `ort` =2.0.0-rc.15 (`load-dynamic`), `ndarray`.

**Spec:** `docs/superpowers/specs/2026-12-24-photo-editor-design.md`. Referencia de comportamiento: el prototipo local `fotos.py` y el spike de modelos (rama local `spike/models-rust`).

## Global Constraints

- Las personas salen de los píxeles originales; ningún paso cambia caras ni cuerpos salvo tono cuando se pide (`light`, `haze`, `detail`, nitidez base).
- Nunca sobrescribir un archivo ni modificar la entrada. Nunca estirar.
- Impresión a 300 dpi: píxeles = mm x 300 / 25.4 redondeado (10x15 → 1181 x 1772). El modo natural no remuestrea y ajusta los dpi.
- Conservar el perfil ICC en la salida (solo fuentes RGB/RGBA).
- Paridad con el prototipo: en imágenes sintéticas, diferencia media <= 2 niveles.
- Fotos y modelos fuera del repo. TDD. Commits convencionales en ramas; `main` solo por PR.
- Descargar ONNX Runtime o una imagen base requiere confirmación del usuario.

## Review Focus

1. Foto sin personas detectadas: error claro y ningún archivo (tarea 4).
2. Recorte que corta a alguien: aviso visible, la salida se genera igual (tareas 4 y 6).
3. Zona marcada fuera de la imagen o con menos de 3 puntos: error antes de cargar modelos (tareas 1 y 6).
4. Foto de 200 MP: no falla por límites del decodificador (tarea 4).
5. Falta el runtime o un modelo: mensaje que dice qué falta, sin volcar detalles internos (tareas 5 y 6).

---

### Task 1: Receta, geometría y puertos

**Files:** Create: `crates/core/src/{recipe.rs,crop.rs,ports.rs}`; Modify: `crates/core/src/lib.rs`, `crates/core/Cargo.toml`

**Interfaces - Produces:**
- `pub enum Mode { Normal, Natural, Whole }`
- `pub struct Recipe { mode: Mode, size: String, blur: u32, center: Option<u32>, people_boxes: Vec<Rect>, background: Vec<Polygon>, front: Vec<Polygon>, calm: Vec<Polygon>, erase: Vec<Polygon>, light: bool, haze: bool, glare: bool, detail: bool }` (serde, `deny_unknown_fields`; por defecto Normal, "10x15", blur 14, resto vacío)
- `pub struct Rect { x0: u32, y0: u32, x1: u32, y1: u32 }`; `pub struct Polygon(pub Vec<(i32, i32)>)`
- `Recipe::validate(&self, width: u32, height: u32) -> Result<(), RecipeError>` (blur 0..=50; >= 3 puntos; todo dentro de la imagen)
- `pub fn crop_box(image: (u32, u32), people: Rect, frame: FrameSize, center: Option<u32>) -> Rect` (mayor caja con la proporción del marco, orientación de la imagen, centrada en las personas, 10 % de aire arriba, dentro de la imagen); `pub fn cuts(crop: Rect, people: Rect) -> bool`
- `pub struct RgbView<'a> { pub width: u32, pub height: u32, pub data: &'a [u8] }`
- `pub trait Segmenter { fn segment(&mut self, image: &RgbView) -> Result<Vec<u8>, PortError>; }`
- `pub trait Inpainter { fn fill(&mut self, image: &RgbView, hole: &[u8]) -> Result<Vec<u8>, PortError>; }`

- [ ] **Step 1: Tests**: `crop_3_by_2_keeps_headroom` (1280x960, personas 60,188,1280,960, 10x15 → 0,103,1280,956); `crop_2_by_3_stays_inside` (900x1600 → caja 900x1350); `crop_follows_a_manual_center` (1600x900, centro 700 → x0 25); `crop_uses_the_frame_ratio` (13x18); `recipe_defaults_from_empty_json`; `recipe_rejects_unknown_fields_and_bad_areas`.
- [ ] **Step 2:** falla. **Step 3:** implementar. **Step 4:** pasa. **Step 5:** commit `feat: add editing recipe, crop geometry and model ports`.

### Task 2: Operaciones de píxel

**Files:** Create: `crates/imaging/src/ops/{mod.rs,curve.rs,filter.rs,mask.rs}`, `crates/imaging/tests/{parity.rs,fixtures/}`, `crates/imaging/tests/fixtures/generate.py`; Modify: `.gitignore` (`!crates/imaging/tests/fixtures/*.png`)

**Interfaces - Produces** (sobre `image::RgbImage` y `GrayImage`; todas devuelven una imagen nueva):
- `curve(img, points: &[(u8,u8)])`
- `gaussian(img, radius)` (sigma = radio, como Pillow); `unsharp(img, radius, percent, threshold)`
- `max_filter(mask, size)`, `min_filter(mask, size)`, `polygons_mask((w,h), &[Polygon]) -> GrayImage`, `composite(top, bottom, mask)`

Curvas: haze `0,0 40,26 128,122 220,205 255,246`; glare `0,0 60,50 130,92 190,126 255,168`; natural fondo `0,6 64,66 128,118 200,170 255,220`; calmar `0,28 128,124 255,222`; luz: personas gamma 0.9, alrededor x0.86.

- [ ] **Step 1:** `generate.py` crea imágenes sintéticas pequeñas y las salidas de Pillow para cada operación (se corre dentro de la imagen Docker del prototipo y se commitean los PNG).
- [ ] **Step 2: Tests** de paridad (media <= 2) para `gaussian`, `unsharp`, `max_filter`, `min_filter`, `curve`; unitarios para `polygons_mask` y `composite`.
- [ ] **Step 3:** falla. **Step 4:** implementar. **Step 5:** pasa; commit `feat: add pixel operations matching the prototype`.

### Task 3: Máscara de personas, fondo y borrado

**Files:** Create: `crates/imaging/src/{people.rs,background.rs,erase.rs}`; Modify: `crates/imaging/src/lib.rs`

**Interfaces - Consumes:** tareas 1 y 2. **Produces:**
- `people_mask(image, boxes, &mut dyn Segmenter) -> Result<GrayImage, PortError>` (pasada completa más una por caja, máximo de ambas)
- `force_background(mask, &[Polygon])`; `drop_loose_blobs(mask)` (quita componentes > 16 con área < 10 % de la mayor); `bounds(mask) -> Option<Rect>` (umbral > 127)
- `blur_background(image, mask, radius)` (desenfoque normalizado solo con fondo: máscara dilatada 9, radio, y radio x3 donde el peso <= 0.05)
- `fit_whole(image, (w,h))` (contener y espejar los bordes)
- `erase(image, &[Polygon], &mut dyn Inpainter)` (por zona: contexto de lado = 1.5 x el mayor lado, máscara dilatada 5, fuera de ella los píxeles no cambian)

- [ ] **Step 1: Tests** con modelos falsos: la caja extra agrega una persona; se descartan manchas chicas; el polígono de fondo se quita sin modificar la máscara original; el desenfoque conserva a las personas y cambia el fondo; la foto entera conserva su borde izquierdo; borrar cambia solo la zona.
- [ ] **Step 2:** falla. **Step 3:** implementar. **Step 4:** pasa. **Step 5:** commit `feat: add people mask, background blur and object removal`.

### Task 4: Pipeline

**Files:** Create: `crates/imaging/src/pipeline.rs`; Modify: `crates/imaging/src/source.rs`

**Interfaces - Produces:**
- `source::load_rgb(path) -> Result<(RgbImage, Option<Vec<u8>>), ImageError>` (orientada, hasta 210 MP)
- `pub trait Step { fn apply(&self, image: RgbImage, ctx: &Context) -> RgbImage; }` (un paso por efecto; el orden vive en un solo lugar; `Context` lleva la máscara)
- `pub struct Output { pub image: RgbImage, pub mask: Option<GrayImage>, pub dpi: f32, pub cuts_people: bool }`
- `run(image, &Recipe, FrameSize, &mut dyn Segmenter, &mut dyn Inpainter) -> Result<Output, EditError>`; `EditError::NoPeople`

Orden: borrar, y luego según el modo:
- Whole: nitidez 1.2/70/2 y ajustar.
- Natural: máscara → recorte, sin remuestrear; la máscara >= 250 pasa a 255.
- Normal: máscara → nitidez → desenfoque → luz → bruma → contraluz → recortar → Lanczos al tamaño → `detail` 2/90/2.

- [ ] **Step 1: Tests**: `normal_mode_writes_print_size_at_300_dpi`; `vertical_photo_gets_a_vertical_print`; `natural_keeps_people_pixels_and_native_size`; `front_stays_and_calm_is_softened`; `blur_zero_keeps_background`; `detail_sharpens_at_print_size`; `no_people_is_an_error`; `reports_a_cut_person`; `whole_mode_never_calls_the_segmenter`; `large_image_is_not_rejected`.
- [ ] **Step 2:** falla. **Step 3:** implementar. **Step 4:** pasa. **Step 5:** commit `feat: run editing recipes`.

### Task 5: Modelos

**Files:** Create: `crates/models/{Cargo.toml,src/{lib.rs,runtime.rs,birefnet.rs,lama.rs}}`

**Interfaces - Produces:** `Runtime::load(path: &Path)`, `BirefNet::open(&Runtime, &Path)` (`Segmenter`), `Lama::open(&Runtime, &Path)` (`Inpainter`), `ModelError` que nombra el archivo faltante. Preparación y salida, como en el spike: BiRefNet 1024x1024, dividir por el máximo, ImageNet, sigmoide, min-max; LaMa 512x512, imagen 0..1, máscara 0/1, salida 0..255.

- [ ] **Step 1: Tests**: unitarios de preparación y posproceso; `missing_model_is_a_clear_error`; un test `#[ignore]` que usa los modelos reales desde `PHOTO_EDITOR_MODELS`.
- [ ] **Step 2:** falla. **Step 3:** implementar. **Step 4:** pasa, y el ignorado se corre a mano en una PC con los modelos. **Step 5:** commit `feat: run cutout and fill models with onnx runtime`.

### Task 6: Comando `edit`

**Files:** Create: `crates/cli/src/edit.rs`, `crates/cli/tests/edit.rs`; Modify: `crates/cli/src/main.rs`, `README.md`

```
photo-editor edit ENTRADA SALIDA [--recipe r.json] [--size 10x15] [--mode normal|natural|whole] [--blur N] [--center X]
  [--person x0,y0,x1,y1]... [--background POLY]... [--front POLY]... [--calm POLY]... [--erase POLY]...
  [--light] [--haze] [--glare] [--detail] [--models DIR] [--runtime DLL]
```

Las opciones pisan lo de `--recipe`. `POLY` = `x,y,x,y,x,y[,...]`. Guarda JPEG calidad 95 4:4:4 o PNG según la extensión, con dpi e ICC, y la máscara en `<nombre>-mascara.png`. `--models` y `--runtime` también por `PHOTO_EDITOR_MODELS` y `ORT_DYLIB_PATH`.

- [ ] **Step 1: Tests**: `whole_mode_works_without_models`; `refuses_to_overwrite_output_or_mask`; `flags_override_the_recipe`; `bad_polygon_fails_before_loading_models`; `missing_models_say_what_to_set`.
- [ ] **Step 2:** falla. **Step 3:** implementar, imprimiendo el aviso cuando `cuts_people`. **Step 4:** pasa. **Step 5:** README y commit `feat: add edit command`.

**Verificación final:** correr `edit` sobre las mismas fotos que el prototipo (fuera del repo), comparar lado a lado y que el usuario apruebe. Docker/Linux queda para la etapa siguiente, junto con la API.
