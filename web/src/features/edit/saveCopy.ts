interface SavePicker {
  showSaveFilePicker?: (options: {
    suggestedName: string;
    /** The browser reopens the folder last used under the same id. */
    id: string;
    startIn: "pictures";
    types: { accept: Record<string, string[]> }[];
  }) => Promise<{
    createWritable: () => Promise<{
      write: (data: Blob) => Promise<void>;
      close: () => Promise<void>;
    }>;
  }>;
}

const content = async (url: string): Promise<Blob> => {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${response.status}`);
  return response.blob();
};

/** Writes the PNG at `url` to a place the person picks, or downloads it. */
export async function saveCopy(url: string, file: string): Promise<"saved" | "downloaded" | "cancelled"> {
  const { showSaveFilePicker } = window as unknown as SavePicker;
  if (!showSaveFilePicker) {
    const link = Object.assign(document.createElement("a"), {
      href: URL.createObjectURL(await content(url)),
      download: file,
    });
    link.click();
    URL.revokeObjectURL(link.href);
    return "downloaded";
  }
  // asked first: the browser only opens the window right after a click
  const target = await showSaveFilePicker({
    suggestedName: file,
    id: "fotos",
    startIn: "pictures",
    types: [{ accept: { "image/png": [".png"] } }],
  }).catch((problem: unknown) => {
    if (problem instanceof DOMException && problem.name === "AbortError") return null;
    throw problem;
  });
  if (!target) return "cancelled";
  const data = await content(url);
  const writable = await target.createWritable();
  await writable.write(data);
  await writable.close();
  return "saved";
}
