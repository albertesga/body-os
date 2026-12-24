/** Copies text. WebKit can refuse the clipboard when the text took a moment to arrive: then
 * it is selected and copied the old way. Rejects when neither works. */
export async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    document.body.append(area);
    area.select();
    const copied = document.execCommand("copy");
    area.remove();
    if (!copied) throw { kind: "unavailable", field: null, message: "No se ha podido copiar la lista." };
  }
}
