// Lista, a partir do CÓDIGO do larp, toda opção do F10 (struct `Setting`) que tem uma variável de ambiente (`env: Some("LARP_X")`):
// o larp trava a linha do menu enquanto a variável existe. O núcleo (core/src/f10.rs) e os testes usam a lista para provar
// que nenhum perfil manda uma dessas variáveis no ambiente. Nada é escrito à mão.
//   node tools/gerar-f10-linhas.mjs <pasta do larp> [saida.json]
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
const [, , fonte, saida = join(import.meta.dirname, "..", "dados", "f10-linhas-larp.json")] = process.argv;
if (!fonte) { console.error("uso: node tools/gerar-f10-linhas.mjs <pasta do larp> [saida.json]"); process.exit(2); }
const arq = "crates/larp-game/src/settings.rs";
const texto = readFileSync(join(fonte, arq), "utf8").replace(/\r/g, "");
const linhas = texto.split("\n");
const achadas = [];
let chave = null, abertura = 0;
linhas.forEach((l, i) => {
  const k = l.match(/^\s*key:\s*"([a-z0-9_]+)"/); if (k) { chave = k[1]; abertura = i + 1; }
  const e = l.match(/^\s*env:\s*Some\("([A-Z0-9_]+)"\)/);
  if (e && chave) { achadas.push({ env: e[1], chave, fonte: `${arq}:${i + 1}` }); chave = null; }
});
const din = linhas.map((l, i) => [l, i + 1]).filter(([l]) => /env:\s*Some\(env\)/.test(l)).map(([, n]) => `${arq}:${n}`);
const git = spawnSync("git", ["-C", fonte, "log", "-1", "--format=%H"], { encoding: "utf8" });
const dados = { esquema: 1, gerado_de: arq, commit: (git.stdout || "").trim() || null, total: achadas.length, linhas: achadas, dinamicas_nao_listadas: din };
writeFileSync(saida, JSON.stringify(dados, null, 1) + "\n");
console.log(`${achadas.length} linhas do F10 com variável; ${din.length} dinâmica(s) (FOV) sem nome fixo; commit ${dados.commit}`);
