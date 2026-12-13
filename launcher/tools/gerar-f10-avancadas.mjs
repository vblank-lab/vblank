// Gera ui/f10-avancadas.json: a lista das opções do menu F10 do jogo (grupos, nomes, valores e textos de ajuda do larp),
// tirada do código do larp, para a tela "avançadas" do Personalizado nunca ficar atrás da build.
//
//   node tools/gerar-f10-avancadas.mjs <pasta do código do larp> [saida.json] [versao-da-build]
//
// Lê crates/larp-game/src/settings.rs, crates/larp-hle/src/settings/look.rs (grupos e abas do menu),
// crates/larp-hle/src/settings/extra.rs (opções de início) e locales/*.json (traduções do próprio larp; sem tradução, inglês).
// Nada é traduzido aqui: o que o larp não traduz fica em inglês.
import { readFileSync, writeFileSync, readdirSync, existsSync } from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const [, , raiz, saida = join(import.meta.dirname, "..", "ui", "f10-avancadas.json"), versao = ""] = process.argv;
if (!raiz) { console.error("use: node tools/gerar-f10-avancadas.mjs <pasta do código do larp> [saida.json] [versao]"); process.exit(2); }
const ler = (p) => readFileSync(join(raiz, p), "utf8");

// ---- o que a tela rápida já cobre, e o que fica de fora (com o motivo) --------------------------------------------
const RAPIDAS = new Set(["upscaler", "upscaler_mode", "frame_rate", "frame_generation", "frame_generator", "resolution", "reflex", "antilag2", "console"]);
const FORA = {
  // bancada, diagnóstico, ações
  bench_run: "bancada: mede o jogo, não é um ajuste", bench_record: "bancada: o próprio larp só mostra quando pedido",
  style: "ação do menu do jogo (muda o visual do próprio menu)", see: "ação do menu do jogo", text: "ação do menu do jogo", export: "ação do menu do jogo", import: "ação do menu do jogo",
  restart: "ação do menu do jogo", heap: "ação: precisa de administrador e mexe no driver da NVIDIA", nvapi_cvv: "diagnóstico do driver da NVIDIA",
  keyboard_driving: "ação do menu do jogo", graphics_preset: "ação que troca vários ajustes de uma vez (o launcher já tem os perfis)", panel_shown: "o painel de agora (F9), não um valor guardado",
  // o launcher decide ou o larp ainda não lê no início
  stream_budget: "o launcher escolhe pela memória da sua placa", card_budget: "o launcher escolhe pela memória da sua placa",
  display_mode: "a linha 'Borderless fullscreen' cobre a mesma coisa", stretch: "ainda não é lido no início pelo larp desta build", mfg_unlocker: "está na parte rápida (RTX 40 e 50, só o desbloqueio embutido)", fg_backend: "o larp usa o dele; trocar pode travar o jogo",
  // arquivo de controles: só existe depois que a pessoa o cria
  sensitivity: "fica no controls.ini, que só existe se a pessoa o criar", invert_y: "fica no controls.ini", wheel_invert: "fica no controls.ini", vehicle_auto_center: "fica no controls.ini",
};

// ---- Rust -> dados ------------------------------------------------------------------------------------------------
function blocos(texto, abre) {
  // devolve o texto de cada `abre ... )`/`}` balanceado, respeitando strings
  const out = []; let i = 0;
  while ((i = texto.indexOf(abre, i)) >= 0) {
    let d = 0, j = i + abre.length - 1, str = false;
    for (; j < texto.length; j++) {
      const c = texto[j];
      if (str) { if (c === "\\") j++; else if (c === '"') str = false; continue; }
      if (c === '"') str = true;
      else if (c === "(" || c === "{" || c === "[") d++;
      else if (c === ")" || c === "}" || c === "]") { d--; if (d === 0) break; }
    }
    out.push(texto.slice(i, j + 1)); i = j + 1;
  }
  return out;
}
const str = (s) => s.replace(/\\\r?\n\s*/g, "").replace(/\\"/g, '"').replace(/\\n/g, "\n").replace(/\\\\/g, "\\");
function literais(t) { return [...t.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => str(m[1])); }
function escolhas(t) { return [...t.matchAll(/\bc\("((?:[^"\\]|\\.)*)",/g)].map((m) => str(m[1])); }

const sRs = ler("crates/larp-game/src/settings.rs");
const consts = {};
for (const m of sRs.matchAll(/const ([A-Z_]+): &\[Choice\] = &\[([^\]]*)\];/g)) consts[m[1]] = escolhas(m[2]);
const linhas = new Map();
const inicio = sRs.indexOf("pub const SETTINGS");
const lista = sRs.slice(inicio);
for (const b of blocos(lista, "Setting {")) {
  const key = /key: "([^"]+)"/.exec(b)?.[1]; if (!key) continue;
  const page = /page: Page::(\w+)/.exec(b)?.[1];
  const ch = /choices: ([A-Z_]+),/.exec(b);
  const valores = ch ? consts[ch[1]] : escolhas(/choices: &\[([\s\S]*?)\],\s*when:/.exec(b)?.[1] ?? "");
  const quando = /when: When::(\w+)/.exec(b)?.[1];
  const env = /env: Some\("([^"]+)"\)/.exec(b)?.[1] ?? null;
  const label = /label: "((?:[^"\\]|\\.)*)"/.exec(b)?.[1]; const about = /about: "((?:[^"\\]|\\.)*)"/.exec(b)?.[1];
  linhas.set(key, { chave: key, tipo: "setting", pagina: page, valores, quando, env, en: { label: label && str(label), about: about && str(about) } });
}
for (const b of blocos(lista, "untested(")) {
  const l = literais(b.slice(0, b.indexOf("0x")));
  const [key, label, about] = l; if (!key) continue;
  const resto = b.slice(b.indexOf("0x"));
  const ch = /Kind::\w+,\s*([A-Z_]+),\s*When/.exec(resto);
  const valores = ch ? consts[ch[1]] : escolhas(/Kind::\w+,\s*&\[([\s\S]*?)\],\s*When/.exec(resto)?.[1] ?? "");
  const quando = /When::(\w+)/.exec(resto)?.[1];
  linhas.set(key, { chave: key, tipo: "setting", pagina: "Untested", valores, quando, env: null, en: { label, about } });
}

// opções de início (menu_style.ini / controls.ini)
const eRs = ler("crates/larp-hle/src/settings/extra.rs");
const inicios = new Map();
for (const b of blocos(eRs.slice(eRs.indexOf("pub(super) const STARTS")), "Start {")) {
  const key = /key: "([^"]+)"/.exec(b)?.[1]; if (!key) continue;
  const store = /store: Store::(\w+)/.exec(b)?.[1];
  const ls = /values: (OFF_ON|ON_OFF|&\[[\s\S]*?\]),\s*first/.exec(b)?.[1] ?? "";
  const vals = ls === "OFF_ON" ? [["0", "menu.choice.off"], ["1", "menu.choice.on"]] : ls === "ON_OFF" ? [["1", "menu.choice.on"], ["0", "menu.choice.off"]]
    : [...ls.matchAll(/\("((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)"\)/g)].map((m) => [m[1], m[2]]);
  inicios.set(key, { chave: key, tipo: "inicio", arquivo: store === "Controls" ? "controls.ini" : "menu_style.ini", valores: vals, env: /first: Some\("([^"]+)"\)/.exec(b)?.[1] ?? null });
}
// o que o `larp run` converte do menu_style.ini para o ambiente no começo (apps/larp/src/run.rs): só essas chaves valem
const rRs = existsSync(join(raiz, "apps/larp/src/run.rs")) ? ler("apps/larp/src/run.rs") : "";
const lidasNoInicio = new Set([...rRs.matchAll(/\("(\w+)",\s*"LARP_\w+",\s*\|v\|/g)].map((m) => m[1]));

// grupos do menu (LARP: look.rs)
const lRs = ler("crates/larp-hle/src/settings/look.rs");
const lay = lRs.slice(lRs.indexOf("const LAYOUT"), lRs.indexOf("];\n", lRs.indexOf("const LAYOUT")) + 2);
const abas = [];
for (const aba of blocos(lay.slice(lay.indexOf("[") + 1), "(")) {
  // (aba, &[ (secao, &[chaves]), ... ])
  const nome = /^\(\s*"([^"]+)"/.exec(aba)?.[1]; if (!nome || !nome.startsWith("look.tab.")) continue;
  const secoes = [];
  for (const s of blocos(aba.slice(aba.indexOf("&[") + 1), "(")) {
    const t = /^\(\s*"([^"]+)"/.exec(s)?.[1]; if (!t) continue;
    secoes.push({ id: t, chaves: [...s.matchAll(/"([*+]?\w+)"/g)].map((m) => m[1]) });
  }
  abas.push({ id: nome, secoes });
}
const quaseNaoTestadas = ["look.tab.quality", "look.tab.shadows", "look.tab.textures", "look.tab.water"];
function abaNaoTestada(k) {
  if (k.includes("shadow") || k.startsWith("rt_")) return 1;
  if (k.startsWith("water") || k.startsWith("volumetrics")) return 3;
  if (k.startsWith("tex_") || k.includes("lod") || k.includes("texture") || k.includes("mip") || k.includes("cull") || k.includes("decoration") || k === "object_detail_distance") return 2;
  return 0;
}

// ---- traduções do larp --------------------------------------------------------------------------------------------
const loc = {};
for (const f of existsSync(join(raiz, "locales")) ? readdirSync(join(raiz, "locales")).filter((x) => x.endsWith(".json")) : []) {
  const j = JSON.parse(ler("locales/" + f)); loc[j.tag] = j.messages;
}
const en = loc.en || {};
const idiomas = Object.keys(loc).sort();
function texto(chaveI18n, ingles) {
  const o = {};
  for (const l of idiomas) if (loc[l][chaveI18n] && (l === "en" || loc[l][chaveI18n] !== en[chaveI18n])) o[l] = loc[l][chaveI18n];
  if (!o.en && ingles) o.en = ingles;
  return o;
}
function rotuloValor(v, chaveI18n) {
  if (chaveI18n) return texto(chaveI18n, en[chaveI18n] ?? chaveI18n);
  const k = "menu.choice." + v.replace(/\s+/g, "_");
  if (en[k]) return texto(k);
  return { en: v };
}

// ---- monta --------------------------------------------------------------------------------------------------------
const incluidas = [], excluidas = [], vistos = new Set();
const grupos = [];
function adiciona(abaId, secaoId, k) {
  const chave = k.replace(/^[*+]/, "");
  vistos.add(chave);
  if (FORA[chave]) { excluidas.push({ chave, motivo: FORA[chave] }); return; }
  if (k.startsWith("*")) { excluidas.push({ chave, motivo: "ação do menu do jogo" }); return; }
  if (RAPIDAS.has(chave)) { excluidas.push({ chave, motivo: "está na parte rápida da tela" }); return; }
  let g = grupos.find((x) => x.id === abaId); if (!g) grupos.push((g = { id: abaId, nome: texto(abaId, en[abaId]), secoes: [] }));
  let s = g.secoes.find((x) => x.id === secaoId); if (!s) g.secoes.push((s = { id: secaoId, nome: texto(secaoId, en[secaoId]), linhas: [] }));
  let l;
  if (k.startsWith("+")) {
    const st = inicios.get(chave); if (!st) { excluidas.push({ chave, motivo: "não achei a definição no código" }); return; }
    if (st.arquivo === "controls.ini") { excluidas.push({ chave, motivo: "fica no controls.ini, que só existe se a pessoa o criar" }); return; }
    if (!lidasNoInicio.has(chave)) { excluidas.push({ chave, motivo: "o larp desta versão não lê do arquivo no início" }); return; }
    l = { chave, arquivo: st.arquivo, rotulo: texto(`look.start.${chave}.label`, chave), ajuda: texto(`look.start.${chave}.about`), valores: st.valores.map(([v, lk]) => ({ id: v, rotulo: rotuloValor(v, lk.includes(".") ? lk : null) })), env: st.env, quando: "inicio" };
  } else {
    const st = linhas.get(chave); if (!st) { excluidas.push({ chave, motivo: "não achei a definição no código" }); return; }
    if (/no reader of it was found/.test(st.en.about || "")) { excluidas.push({ chave, motivo: "o próprio larp diz que o jogo não lê este valor" }); return; }
    l = { chave, arquivo: "settings.ini", rotulo: texto(`setting.${chave}.label`, st.en.label), ajuda: texto(`setting.${chave}.about`, st.en.about), valores: [{ id: "default", rotulo: texto("menu.value.default", "default") }, ...st.valores.map((v) => ({ id: v, rotulo: rotuloValor(v) }))], env: st.env, quando: (st.quando || "").toLowerCase(), naoTestada: st.pagina === "Untested" };
  }
  incluidas.push(chave); s.linhas.push(l);
}
for (const a of abas) for (const s of a.secoes) for (const k of s.chaves) adiciona(a.id, s.id, k);
// o que o menu coloca sozinho nas abas de "não testadas"
for (const [chave, st] of linhas) {
  if (vistos.has(chave)) continue;
  if (st.pagina === "Untested") adiciona(quaseNaoTestadas[abaNaoTestada(chave)], "look.section.untested", chave);
  else adiciona("look.tab.display", "look.section.other", chave); // "Other" na primeira aba
}
const commit = (spawnSync("git", ["-C", raiz, "log", "-1", "--format=%H"], { encoding: "utf8" }).stdout || "").trim() || null;
const dados = { esquema: 1, versao_larp: versao, commit, gerado_de: "crates/larp-game/src/settings.rs, crates/larp-hle/src/settings/{look,extra}.rs, locales/*.json", idiomas_do_larp: idiomas, total: incluidas.length, grupos, fora: excluidas };
writeFileSync(saida, JSON.stringify(dados, null, 1) + "\n");
console.log(`${incluidas.length} opções em ${grupos.length} grupos; ${excluidas.length} de fora; idiomas do larp: ${idiomas.join(" ")}`);
for (const e of excluidas) console.log(`  fora: ${e.chave} (${e.motivo})`);
