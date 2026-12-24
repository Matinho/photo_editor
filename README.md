# photo_editor

Editor de fotos para portarretratos: recorte, mejoras y hoja de impresion.

Estado: están implementados la hoja de impresión (`sheet`) y la edición de fotos por línea de comandos (`edit`); el resto está diseñado en `docs/superpowers/specs/`.

## Uso: hoja de impresión

Arma hojas carta en PDF con fotos ya terminadas (recortadas a la proporción del portarretrato).

```sh
cargo build --release --locked
./target/release/photo-editor sheet --out hojas.pdf foto1.jpg "foto 2.jpg@13x18=3"
```

```text
photo-editor sheet --out hojas.pdf [--size 10x15] [--sizes frame-sizes.toml] [--margin 5] FOTO[@TAMAÑO][=COPIAS]...
```

- `@TAMAÑO`: nombre del catálogo (`frame-sizes.toml`) o `ANCHOxALTO` en cm. Sin él se usa `--size` (por defecto `10x15`).
- `=COPIAS`: de 1 a 100 (por defecto 1). Un sufijo que no sea válido se toma como parte del nombre del archivo.
- `--sizes`: catálogo de tamaños propio, en lugar del incluido.
- `--margin`: margen de la hoja en mm, de 0 a 50 (por defecto 5). Muchas impresoras no llegan al borde.
- Una foto cuya proporción difiere hasta un 0,5 % de la del tamaño se acepta y se ajusta en esa medida.
- Si la proporción de una foto no coincide con su tamaño, o algo falla, no se crea el PDF. Un archivo existente nunca se sobrescribe.

En Windows, PowerShell y cmd no expanden comodines como `*.jpg`. Para pasar todos los JPG de la carpeta actual desde PowerShell (con `photo-editor` en el `PATH`):

```powershell
photo-editor sheet --out hojas.pdf (Get-ChildItem -File -Filter *.jpg).FullName
```

### Privacidad

Los JPEG se incrustan en el PDF con sus metadatos originales, incluida la ubicación GPS (salvo los que hay que convertir: rotados por EXIF, en grises o CMYK). Quita los metadatos de las fotos antes de generar un PDF que vayas a enviar a una imprenta.

## Uso: editar una foto

Recorta a la proporción del portarretrato, desenfoca el fondo y aplica mejoras.

```sh
photo-editor edit foto.jpg lista.jpg --size 13x18 --models modelos --runtime onnxruntime.dll
```

```text
photo-editor edit ENTRADA SALIDA [--recipe r.json] [--size 10x15] [--mode normal|natural|whole] [--blur N] [--center X]
  [--person x0,y0,x1,y1]... [--background POLY]... [--front POLY]... [--calm POLY]... [--erase POLY]...
  [--light] [--haze] [--glare] [--detail] [--models CARPETA] [--runtime BIBLIOTECA]
```

`POLY` es `x,y,x,y,x,y[,...]`. `--blur` va de 0 a 50 (por defecto 14). Todas las coordenadas van en píxeles de la foto tal como se ve, ya aplicada la rotación EXIF. Al marcar un objeto para borrar, deja algo de margen a su alrededor.

- `--mode normal` (por defecto): recorta, desenfoca el fondo y sale a 300 ppp. `natural`: fondo suavizado sin tocar a las personas, sin reescalar. `whole`: la foto entera, sin recorte; no necesita modelos (salvo con `--erase`).
- `--person` marca a cada persona; `--background` quita de las personas lo que no lo es; `--erase` borra objetos; `--front` y `--calm` solo actúan en `natural`; `--center` mueve el recorte. `--light`, `--haze`, `--glare` y `--detail` solo actúan en `normal`.
- `--recipe` lee las mismas opciones de un JSON. Las opciones de la línea de comandos pisan las del archivo (las listas se reemplazan enteras; las mejoras solo se pueden activar):

```json
{ "mode": "normal", "size": "10x15", "blur": 14, "center": 800,
  "people_boxes": [{ "x0": 100, "y0": 50, "x1": 900, "y1": 1200 }],
  "erase": [[[10, 10], [60, 10], [60, 80]]], "light": true }
```

La salida es JPEG (calidad 95, 4:4:4) o PNG según la extensión, con su resolución y el perfil de color de la original. Salvo en `whole`, la máscara de personas se guarda al lado como `<nombre>-mascara.png`. Nunca se sobrescribe un archivo y, si algo falla, no queda ninguno. La salida no copia los metadatos (EXIF, ubicación) de la foto.

### Modelos

Hacen falta [ONNX Runtime](https://github.com/microsoft/onnxruntime/releases) 1.17 o posterior y una carpeta con `birefnet-portrait.onnx` (recorte de personas) y `lama_fp32.onnx` (borrado de objetos); no vienen en el repositorio. Se indican con `--models` y `--runtime`, o con las variables `PHOTO_EDITOR_MODELS` y `ORT_DYLIB_PATH`. `--runtime` es la ruta a un archivo (`onnxruntime.dll`, `libonnxruntime.so`), no un nombre a buscar en el sistema.

## Imprimir

- Imprimir al **100 % / tamaño real**, sin "ajustar a página".
- Probar primero con la primera hoja y medir una foto con una regla antes de imprimir el resto.

## La aplicación web (Docker)

1. Copiar `birefnet-portrait.onnx` y `lama_fp32.onnx` en la carpeta `models/`.
2. Levantarla:

   ```powershell
   docker compose up -d --build
   ```

3. Abrir http://localhost:8000. Solo responde a esta PC.
4. Detenerla con `docker compose down`.

Las fotos guardadas quedan en `data/Listas`. Para usar otra carpeta, definir
`PHOTOS_DIR` antes de `docker compose up` (se crean `Listas` y `.work` adentro).

Con los modelos, cada foto tarda de 20 a 60 s y la aplicación usa hasta unos 7 GB
de memoria.

La pantalla tiene cuatro secciones: **Editar** (subir, ajustar, marcar sobre la
foto, procesar y guardar en Mis fotos o una copia en la carpeta que elijas;
el nombre viene sugerido), **Mis fotos**, **Imprimir** (copias y hoja PDF) y
**Ayuda**, que explica cada modo y marca, y el uso por comando y por API.

Desarrollo de la pantalla: `pnpm install`, `pnpm test` y `pnpm dev` dentro de `web/`.
La prueba de punta a punta (`pnpm e2e`) necesita la aplicación levantada y guarda
una foto sintética en la carpeta de datos.

