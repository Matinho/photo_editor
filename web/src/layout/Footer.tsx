export function Footer() {
  return (
    <footer className="border-t border-stone-300 bg-white text-sm text-stone-600">
      <div className="mx-auto flex max-w-5xl flex-wrap justify-between gap-2 px-4 py-3">
        <p>Las fotos quedan en esta computadora.</p>
        <p>
          También funciona por comando y por API.{" "}
          <a className="underline" href="#ayuda">
            Ver cómo
          </a>
        </p>
      </div>
    </footer>
  );
}
