// Copia o aviso "falta o WebView2" de cada ui/i18n/<idioma>.json para ui/idiomas.json, porque o núcleo precisa dele
// antes de a interface existir. Rode depois de mexer em `webview.falta` de qualquer idioma (o teste do núcleo confere).
//   node tools/gerar-idiomas.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const ui = join(import.meta.dirname, "..", "ui"), arq = join(ui, "idiomas.json");
const lista = JSON.parse(readFileSync(arq, "utf8"));
for (const e of lista) e.webview = JSON.parse(readFileSync(join(ui, "i18n", `${e.codigo}.json`), "utf8"))["webview.falta"];
writeFileSync(arq, JSON.stringify(lista, null, 1) + "\n");
console.log(`idiomas.json: ${lista.length} idiomas com o aviso do WebView2`);
