# photo_editor

Editor de fotos para portarretratos: recorte, mejoras y hoja de impresion.

Estado: la etapa 1 (comando de hoja de impresión) está implementada; el resto está diseñado en `docs/superpowers/specs/`.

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

## Imprimir

- Imprimir al **100 % / tamaño real**, sin "ajustar a página".
- Probar primero con la primera hoja y medir una foto con una regla antes de imprimir el resto.
