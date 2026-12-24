# Print Sheet Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Un comando que arma un PDF carta, listo para imprimir, con fotos ya terminadas en el tamaño de cada portarretrato.

**Architecture:** Workspace de Cargo. `core` decide tamaños y posiciones en milímetros sin tocar archivos; `imaging` lee imágenes y escribe el PDF; `cli` une ambos.

**Tech Stack:** Rust 2021; `serde`, `toml`, `thiserror` (core); `image`, `pdf-writer`, `miniz_oxide` (imaging); `clap` derive, `anyhow`, `assert_cmd` (cli). Versiones con `cargo add` y `Cargo.lock` commiteado.

**Spec:** `docs/superpowers/specs/2026-12-24-photo-editor-design.md`

## Global Constraints

- Carta 215.9 x 279.4 mm. Separación 3 mm. Margen configurable, 5 mm por defecto.
- Tamaños por defecto: 10x15, 13x18, 15x20 (cm) y medida libre.
- Nunca achicar, estirar ni recortar una foto. Nunca sobrescribir un archivo.
- Marcas de corte fuera de las fotos. Índice de qué fotos y copias lleva cada hoja.
- TDD, cobertura mínima 80 %. Sin fotos personales en el repo: los tests generan sus imágenes.
- Commits convencionales en ramas; `main` solo por pull request.
- Esta etapa no crea puertos (`PhotoStore` y demás llegan con la API).

## Review Focus

1. Foto de celular con orientación EXIF: se imprime derecha y con la proporción real (test en tarea 3).
2. Foto con perfil de color Display P3: el PDF conserva el perfil (tarea 4).
3. Nombres con tildes, comas o `=`: se leen bien y salen legibles en el índice (tareas 4 y 5).
4. El PDF de salida ya existe: error, sin tocarlo (tarea 5).
5. Tamaño que no entra en la hoja con ese margen: error que nombra la foto, sin PDF a medias (tareas 2 y 5).

---

### Task 1: Workspace y tamaños

**Files:** Create: `Cargo.toml`, `crates/core/{Cargo.toml,src/lib.rs,src/size.rs}`, `frame-sizes.toml`, `.github/workflows/ci.yml`

**Interfaces - Produces:** (`photo_editor_core`)
- `pub struct FrameSize { pub width_mm: f32, pub height_mm: f32 }` (width <= height)
- `pub struct SizeCatalog`; `SizeCatalog::from_toml(&str) -> Result<Self, SizeError>`; `resolve(&self, name: &str) -> Result<FrameSize, SizeError>` (nombre del catálogo o `AxB` en cm)

- [ ] **Step 1: Tests en `size.rs`**

```rust
const TOML: &str = "[sizes]\n\"10x15\" = [10, 15]\n\"13x18\" = [13, 18]\n";
#[test] fn resolves_catalog_and_custom_sizes() {
    let c = SizeCatalog::from_toml(TOML).unwrap();
    assert_eq!(c.resolve("10x15").unwrap(), FrameSize { width_mm: 100.0, height_mm: 150.0 });
    assert_eq!(c.resolve("15x9").unwrap(), FrameSize { width_mm: 90.0, height_mm: 150.0 });
}
#[test] fn rejects_invalid_sizes() {
    let c = SizeCatalog::from_toml(TOML).unwrap();
    for bad in ["", "10", "0x15", "-1x5", "axb", "NaNx3", "infx3"] { assert!(c.resolve(bad).is_err(), "{bad}"); }
    assert!(SizeCatalog::from_toml("[sizes]\n\"x\" = [0, 1]").is_err());
}
```

- [ ] **Step 2:** `cargo test -p photo_editor_core` falla (no existe).
- [ ] **Step 3:** Implementar. `frame-sizes.toml` con los tres tamaños por defecto. CI: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- [ ] **Step 4:** `cargo test` pasa.
- [ ] **Step 5:** Commit `feat: add frame size catalog`.

### Task 2: Distribución en hojas

**Files:** Create: `crates/core/src/layout.rs`; Modify: `crates/core/src/lib.rs`

**Interfaces - Consumes:** `FrameSize`. **Produces:**
- `pub struct Print { pub id: usize, pub size: FrameSize, pub landscape: bool }` (orientación de la foto)
- `pub struct Placement { pub id: usize, pub x_mm: f32, pub y_mm: f32, pub width_mm: f32, pub height_mm: f32, pub rotated: bool }` (origen arriba a la izquierda; `rotated` = girada 90° respecto de la foto)
- `pub struct Paper { pub width_mm: f32, pub height_mm: f32, pub margin_mm: f32, pub gap_mm: f32, pub index_mm: f32 }`; `Paper::letter(margin_mm: f32)` con gap 3 e índice 4
- `pub fn layout(prints: &[Print], paper: &Paper) -> Result<Vec<Vec<Placement>>, LayoutError>`; `LayoutError::DoesNotFit { id }`

Algoritmo: ordenar por área descendente (estable). Cada foto va al primer estante de la primera hoja donde entre (alto <= alto del estante y entra a lo ancho). Si no, estante nuevo: la orientación con más fotos por estante, `floor((ancho_util+gap)/(w+gap))`, y a igualdad la de menor alto; si no entra en lo que queda de la hoja, la otra; si tampoco, hoja nueva. Cada estante se centra horizontalmente; los estantes empiezan en el margen superior.

- [ ] **Step 1: Tests** (helper `n_prints(n, w, h)`; tolerancia 0.01 mm)

```rust
#[test] fn three_10x15_per_letter_sheet() {
    let pages = layout(&n_prints(3, 100.0, 150.0), &Paper::letter(5.0)).unwrap();
    assert_eq!(pages.len(), 1);
    let xy: Vec<_> = pages[0].iter().map(|p| (p.x_mm, p.y_mm, p.width_mm)).collect();
    assert_close(&xy, &[(6.45, 5.0, 100.0), (109.45, 5.0, 100.0), (32.95, 158.0, 150.0)]);
}
#[test] fn counts_per_sheet() {
    for (w, h, n, sheets) in [(100.0, 150.0, 11, 4), (130.0, 180.0, 2, 1), (150.0, 200.0, 2, 2)] {
        assert_eq!(layout(&n_prints(n, w, h), &Paper::letter(5.0)).unwrap().len(), sheets);
    }
}
#[test] fn oversize_print_is_an_error() {
    assert_eq!(layout(&n_prints(1, 220.0, 300.0), &Paper::letter(5.0)), Err(LayoutError::DoesNotFit { id: 0 }));
}
#[test] fn mixed_sizes_never_overlap_nor_leave_the_margins() {
    let mut prints = n_prints(4, 100.0, 150.0);
    prints.extend(n_prints(2, 130.0, 180.0));
    prints.extend(n_prints(1, 150.0, 200.0));
    for (id, p) in prints.iter_mut().enumerate() { p.id = id; }
    let pages = layout(&prints, &Paper::letter(5.0)).unwrap();
    let mut seen: Vec<usize> = pages.iter().flatten().map(|p| p.id).collect();
    seen.sort();
    assert_eq!(seen, (0..7).collect::<Vec<_>>());
    for page in &pages {
        for (i, a) in page.iter().enumerate() {
            assert!(a.x_mm >= 4.99 && a.y_mm >= 4.99);
            assert!(a.x_mm + a.width_mm <= 210.91 && a.y_mm + a.height_mm <= 270.41);
            for b in &page[i + 1..] {
                assert!(a.x_mm + a.width_mm + 2.99 <= b.x_mm || b.x_mm + b.width_mm + 2.99 <= a.x_mm
                    || a.y_mm + a.height_mm + 2.99 <= b.y_mm || b.y_mm + b.height_mm + 2.99 <= a.y_mm);
            }
        }
    }
}
```

- [ ] **Step 2:** falla. **Step 3:** implementar. **Step 4:** pasa. **Step 5:** commit `feat: lay out prints on letter sheets`.

### Task 3: Lectura de imágenes

**Files:** Create: `crates/imaging/{Cargo.toml,src/lib.rs,src/source.rs}`

**Interfaces - Consumes:** `FrameSize`. **Produces:** (`photo_editor_imaging`)
- `pub struct Source { pub width_px: u32, pub height_px: u32, pub icc: Option<Vec<u8>>, pub data: PixelData }` (medidas ya orientadas)
- `pub enum PixelData { Jpeg(Vec<u8>), Rgb(Vec<u8>) }` (`Jpeg` solo si es RGB sin rotación EXIF: se incrusta sin recomprimir)
- `pub fn load(path: &Path) -> Result<Source, ImageError>`
- `Source::is_landscape(&self) -> bool`; `Source::matches(&self, size: FrameSize) -> bool` (proporción de lados con tolerancia 0.5 %)

- [ ] **Step 1: Tests** (imágenes generadas en un directorio temporal): `png_loads_as_rgb_with_its_dimensions`; `plain_jpeg_keeps_its_original_bytes`; `exif_rotated_jpeg_swaps_dimensions_and_is_decoded` (JPEG 40x60 con orientación 6 → 60x40, `Rgb`); `ratio_check`: 1416x944 y 1772x1181 coinciden con 100x150, 3000x4000 no; `corrupt_file_is_an_error`.
- [ ] **Step 2:** falla. **Step 3:** implementar (orientación y perfil ICC desde el `ImageDecoder` de `image`). **Step 4:** pasa. **Step 5:** commit `feat: load images with orientation and color profile`.

### Task 4: PDF

**Files:** Create: `crates/imaging/src/pdf.rs`

**Interfaces - Consumes:** `Placement`, `Paper`, `Source`. **Produces:**
`pub fn write_sheets(pages: &[Vec<Placement>], sources: &[Source], labels: &[String], paper: &Paper) -> Vec<u8>` (`sources[id]`, `labels[id]`)

Página de 612 x 792 pt (`mm * 72 / 25.4`). Rotación por matriz, sin tocar píxeles. Con ICC, espacio `ICCBased`; sin ICC, `DeviceRGB`. Índice en Helvetica 6 pt con WinAnsi en la franja inferior: `Hoja 1 de 4: nombre (x2), otro`. Marcas de corte: segmentos de 3 mm a 1 mm de cada esquina; se omite el que toque una foto.

- [ ] **Step 1: Tests**: `one_page_per_layout_page_in_letter_size` (cuenta `/MediaBox [0 0 612 792]`); `photo_is_placed_at_physical_size` (100x150 mm → matriz `283.46 0 0 425.2`); `jpeg_is_embedded_untouched` (los bytes originales están en el PDF); `icc_profile_is_kept` (aparece `ICCBased`); `index_keeps_accents` (`Mamá` sale como bytes WinAnsi); `cut_marks_never_cross_a_photo` (test sobre la función `cut_marks(page) -> Vec<Segment>`).
- [ ] **Step 2:** falla. **Step 3:** implementar. **Step 4:** pasa. **Step 5:** commit `feat: write print sheets as PDF`.

### Task 5: Comando `sheet`

**Files:** Create: `crates/cli/{Cargo.toml,src/main.rs,src/sheet.rs,tests/sheet.rs}`; Modify: `README.md`

**Interfaces - Consumes:** todo lo anterior.

```
photo-editor sheet --out hojas.pdf [--size 10x15] [--sizes frame-sizes.toml] [--margin 5] FOTO[@TAMAÑO][=COPIAS]...
```

`=COPIAS` solo si el sufijo es un entero de 1 a 100; `@TAMAÑO` solo si resuelve como tamaño; si no, son parte del nombre. Margen de 0 a 50. Sin `--sizes`, usa los tamaños por defecto compilados desde `frame-sizes.toml`.

- [ ] **Step 1: Tests** de integración con `assert_cmd`: `builds_a_pdf_from_photos_with_copies_and_sizes`; `accepts_names_with_spaces_commas_accents_and_equals`; `refuses_to_overwrite_output` (contenido intacto, salida distinta de 0); `ratio_mismatch_names_the_photo_and_writes_nothing`; `oversize_names_the_photo_and_writes_nothing`.
- [ ] **Step 2:** falla. **Step 3:** implementar; validar todo antes de crear la salida (`create_new`). **Step 4:** pasa.
- [ ] **Step 5:** README: uso y "imprimir al 100 % / tamaño real, sin ajustar a página; probar la primera hoja con una regla". Commit `feat: add sheet command`.

**Verificación final:** generar las hojas con fotos terminadas reales (fuera del repo), renderizar y revisar a ojo; el usuario imprime una hoja y mide con regla.
