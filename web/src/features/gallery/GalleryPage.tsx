import { savedUrl } from "../../api";
import { card } from "../../ui";

export function GalleryPage({ names }: { names: string[] }) {
  return (
    <section className={card}>
      <h2 className="text-lg font-semibold">Mis fotos</h2>
      {names.length === 0 ? (
        <p>
          Todavía no hay fotos guardadas.{" "}
          <a className="underline" href="#editar">
            Editar una foto
          </a>
        </p>
      ) : (
        <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4">
          {names.map((name) => (
            <li key={name}>
              <figure className="space-y-1">
                <img
                  className="aspect-square w-full rounded bg-stone-100 object-contain"
                  src={savedUrl(name)}
                  alt={name}
                  loading="lazy"
                />
                <figcaption className="text-sm break-words">{name}</figcaption>
              </figure>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
