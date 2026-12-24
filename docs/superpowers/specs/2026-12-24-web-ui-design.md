# photo_editor - rediseño de la pantalla web

Estado: **pendiente de aprobación**. Fecha: 2026-12-24.

## Para qué

La pantalla actual no explica cómo se usa ni tiene navegación. La nueva tiene que poder usarla alguien sin ayuda: barra de menú, pasos a la vista, botones claros, página de ayuda y pie.

## Objetivos

- Editor en una sola pantalla: cambiar un ajuste y volver a procesar sin volver atrás.
- Explicación de uso: tira de pasos en el editor, texto corto bajo cada ajuste y página de ayuda.
- Marcar zonas con el mouse (la app anterior lo tenía).
- El back sigue independiente: se usa por comando o por API; la pantalla solo llama a la API.

No objetivos: borrar o renombrar fotos guardadas, historial de cambios, uso desde el celular como prioridad, varios idiomas, login.

## Alternativas consideradas

| Opción | A favor | En contra |
|---|---|---|
| A. Asistente paso a paso | Guía más la primera vez | Corregir un ajuste obliga a ir y volver |
| **B. Editor en una pantalla** (elegida) | Iterar es directo; las zonas tienen lugar | Más controles a la vista |

## Estructura

Barra superior: **Editar**, **Mis fotos** (con cantidad), **Imprimir**, **Ayuda**. Pie en todas: las fotos quedan en esta computadora; también hay comando y API.

La sección se elige con el `#` de la dirección, sin librería de rutas. El editor no pierde la foto al cambiar de sección.

### Editar

- Tira de 4 pasos (subir, ajustar, procesar, guardar e imprimir) con el paso actual resaltado.
- Izquierda: elegir foto, portarretratos, modo, ajustes del modo y botón **Procesar**.
- Derecha: imagen grande. Sin foto, zona para arrastrar una. Con foto, botones **Original / Resultado / Recorte** y la barra de marcas. Debajo, nombre y **Guardar**.

Modos, con sus nombres en pantalla:

| Pantalla | Receta | Qué dice la ayuda | Ajustes que se muestran |
|---|---|---|---|
| Desenfocado | `normal` | Recorta, desenfoca el fondo y sale a 300 ppp | desenfoque, luz, bruma, contraluz, nitidez |
| Natural | `natural` | Fondo suavizado sin tocar a las personas, sin reescalar | desenfoque, solo si el código lo usa en este modo |
| Sin recortar | `whole` | La foto entera | ninguno |

### Marcas

| Botón | Campo de la receta | Cómo se marca | Modos |
|---|---|---|---|
| Persona | `people_boxes` | arrastrar un rectángulo | Desenfocado, Natural |
| No es persona | `background` | puntos y **Cerrar zona** | Desenfocado, Natural |
| Borrar objeto | `erase` | puntos y **Cerrar zona** | todos |
| Adelante (mesa) | `front` | puntos y **Cerrar zona** | Natural |
| Atenuar | `calm` | puntos y **Cerrar zona** | Natural |
| Centro del recorte | `center` | un clic | Desenfocado, Natural |

- Se marca sobre el original; las coordenadas van en píxeles de la foto, no de la pantalla.
- **Deshacer** quita el último punto o la última marca; **Borrar marcas** quita todas.
- Una marca que el modo actual no usa no se envía. No se pierde al cambiar de modo.
- Reemplaza el campo numérico "Centro horizontal (px)".

### Mis fotos

Grilla con miniatura y nombre de cada foto guardada.

### Imprimir

Las mismas miniaturas con la cantidad de copias, tamaño en la hoja, **Crear hoja PDF**, descarga y el aviso de imprimir al 100 %.

### Ayuda

Los 4 pasos, qué hace cada modo y cada marca, cómo imprimir, y ejemplos de uso por comando y por API.

## Cambios en el back

Uno solo, porque hoy no hay forma de ver una foto guardada: `GET /api/saved/{name}` devuelve la imagen, con la misma validación de nombre que el resto. Nada cambia en `core`, `imaging`, `models` ni en el comando.

De paso se corrigen dos detalles ya anotados en la pantalla: doble clic en **Guardar** muestra un falso "ya existe", y los errores 413 y 422 muestran solo un número.

## Errores

Los mensajes siguen apareciendo junto al botón que los causó. Los avisos actuales (recorte que corta personas, app apagada) se mantienen.

## Tests

TDD. Vitest + Testing Library para navegación, controles por modo, marcas y conversión de coordenadas; test de API para `GET /api/saved/{name}`; el recorrido de Playwright se actualiza e incluye una marca. Cobertura mínima 80 %. Sin fotos personales en el repo.

## A criterio de quien lo programe

Colores y espaciados (Tailwind, sin librería de componentes ni de dibujo: las marcas van en un SVG sobre la imagen). Las miniaturas usan la foto completa; si con muchas fotos se hace lento, se agregan miniaturas en el back.
