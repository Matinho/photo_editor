import type { ReactNode } from "react";
import { card } from "../../ui";

const steps = [
  "Sube una foto JPG o PNG: con el botón o arrastrándola a la pantalla.",
  "Elige el portarretratos, el modo y los ajustes. Si hace falta, marca zonas sobre la foto.",
  "Toca Procesar y compara el resultado con el original.",
  "Ponle un nombre, toca Guardar y en Imprimir arma la hoja PDF.",
];

const modes = [
  ["Desenfocado", "Recorta a la medida, desenfoca el fondo y deja la foto lista a 300 ppp."],
  ["Natural", "Suaviza el fondo sin tocar a las personas y sin cambiar el tamaño de la foto."],
  ["Sin recortar", "Usa la foto entera."],
];

const marks = [
  ["Persona", "Arrastra un rectángulo sobre cada persona que no se haya detectado bien."],
  ["No es persona", "Rodea con puntos lo que se tomó por persona y no lo es."],
  ["Borrar objeto", "Rodea con puntos lo que quieres quitar, con un poco de margen."],
  ["Adelante (mesa)", "Rodea lo que está delante y no debe suavizarse. Solo en Natural."],
  ["Atenuar", "Rodea una zona brillante o llamativa para calmarla. Solo en Natural."],
  ["Centro", "Toca el punto que debe quedar en el medio del recorte."],
];

const commands = `photo-editor edit foto.jpg lista.jpg --size 10x15 --models models --runtime onnxruntime.dll
photo-editor sheet --out hojas.pdf lista.jpg=2`;

const api = `curl http://localhost:8000/api/sizes
curl -X POST http://localhost:8000/api/photos -H "Content-Type: image/jpeg" --data-binary @foto.jpg
curl -X POST http://localhost:8000/api/edits -H "Content-Type: application/json" \\
  -d '{"photo":"ID","recipe":{"mode":"normal","size":"10x15"}}'
curl http://localhost:8000/api/jobs/TRABAJO
curl -o lista.jpg http://localhost:8000/api/images/RESULTADO`;

const Terms = ({ items }: { items: string[][] }) => (
  <dl className="space-y-1">
    {items.map(([term, text]) => (
      <div key={term} className="flex flex-wrap gap-x-2">
        <dt className="font-semibold">{term}:</dt>
        <dd>{text}</dd>
      </div>
    ))}
  </dl>
);

const Part = ({ title, children }: { title: string; children: ReactNode }) => (
  <section className={card}>
    <h3 className="text-lg font-semibold">{title}</h3>
    {children}
  </section>
);

export function HelpPage() {
  return (
    <div className="space-y-4">
      <h2 className="text-2xl font-bold">Cómo usarlo</h2>
      <Part title="Los 4 pasos">
        <ol className="list-decimal space-y-1 pl-5">
          {steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      </Part>
      <Part title="Modos">
        <Terms items={modes} />
      </Part>
      <Part title="Marcas sobre la foto">
        <Terms items={marks} />
      </Part>
      <Part title="Imprimir">
        <p>Imprime el PDF a tamaño real (100 %), sin ajustar a la página.</p>
        <p>Prueba con la primera hoja y mide una foto con una regla antes de imprimir el resto.</p>
      </Part>
      <Part title="Sin la pantalla: por comando">
        <pre className="overflow-x-auto rounded bg-stone-100 p-3 text-sm">{commands}</pre>
      </Part>
      <Part title="Sin la pantalla: por API">
        <pre className="overflow-x-auto rounded bg-stone-100 p-3 text-sm">{api}</pre>
      </Part>
    </div>
  );
}
