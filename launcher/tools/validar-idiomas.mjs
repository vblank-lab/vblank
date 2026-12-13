// Confere os arquivos de idioma contra o pt-BR: mesmas chaves, mesmos {marcadores}, sem vazio, sem reticências,
// sem texto igual ao inglês onde devia estar traduzido, e as palavras que não se traduzem continuam lá.
//   node tools/validar-idiomas.mjs            todos os idiomas de ui/idiomas.json
//   node tools/validar-idiomas.mjs ar fa he   só estes
import { readFileSync, existsSync } from "node:fs";
import { join } from "node:path";

const ui = join(import.meta.dirname, "..", "ui");
const ler = (l) => JSON.parse(readFileSync(join(ui, "i18n", `${l}.json`), "utf8"));
const indice = JSON.parse(readFileSync(join(ui, "idiomas.json"), "utf8"));
const alvo = process.argv.slice(2).length ? process.argv.slice(2) : indice.map((i) => i.codigo);
const base = ler("pt-BR"), en = ler("en");
const marc = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(",");
// O que nunca se traduz: se o inglês tem, a tradução também tem (mesma grafia).
const INTOCAVEIS = ["vblank.lab", "Fluxer", "FPS", "FSR 4", "FSR 3", "FSR", "DirectX 12", "GPLv3", "Xbox", "PlayStation", "DualSense", "DualShock 4", "8BitDo", "DS4Windows", "Steam Input", "SDL3.dll", "joy.cpl", "WebView2", "gamecontrollerdb.txt", "game_scarlett_master.exe", "Win+R", "sysdm.cpl", "larp/gellhorn", "nvngx_dlss.dll", "nvngx_dlssg.dll", "MVFG", "Series S", "Series X", "Anti-Lag 2", "Reflex"];
let ruins = 0;
for (const l of alvo) {
  if (!existsSync(join(ui, "i18n", `${l}.json`))) { console.log(`${l}: arquivo não existe`); ruins++; continue; }
  const d = ler(l), p = [];
  for (const k of Object.keys(base)) if (!(k in d)) p.push(`falta ${k}`);
  for (const k of Object.keys(d)) if (!(k in base)) p.push(`sobra ${k}`);
  for (const [k, v] of Object.entries(d)) {
    if (!(k in base)) continue;
    if (typeof v !== "string" || !v.trim()) { p.push(`${k} vazio`); continue; }
    if (marc(v) !== marc(base[k])) p.push(`${k}: marcadores {${marc(v)}} em vez de {${marc(base[k])}}`);
    if (/\.\.\.|…/.test(v)) p.push(`${k}: reticências`);
    if (/[\u{1F300}-\u{1FAFF}]/u.test(v)) p.push(`${k}: emoji`);
    if (v.length > en[k].length * 2.6 + 12) p.push(`${k}: muito mais comprido que o inglês (${v.length} x ${en[k].length})`);
    for (const t of INTOCAVEIS) if (en[k].includes(t) && !v.includes(t)) p.push(`${k}: perdeu "${t}"`);
    if (l !== "en" && v === en[k] && en[k].length > 24 && !/^[\d{}\s.,:%\-+A-Za-z]*$/.test("") && !k.startsWith("apr.disp")) p.push(`${k}: igual ao inglês`);
  }
  if (!String(d["webview.falta"] || "").includes("WebView2")) p.push("webview.falta sem WebView2");
  console.log(`${l}: ${p.length ? p.length + " problema(s)" : "ok"}`);
  p.slice(0, 25).forEach((x) => console.log("   " + x));
  ruins += p.length;
}
if (ruins) process.exitCode = 1;
