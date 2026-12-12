// Servidor estático mínimo (só 127.0.0.1) para abrir a interface em modo demonstração e tirar prints.
//   node tools/servir-ui.mjs [porta] [pasta]   (pasta padrão: ui/; o teste ponta a ponta serve a build falsa)
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";

const raiz = normalize(process.argv[3] || join(fileURLToPath(new URL(".", import.meta.url)), "..", "ui"));
const tipos = { ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript", ".json": "application/json; charset=utf-8", ".woff2": "font/woff2", ".svg": "image/svg+xml" };
const porta = Number(process.argv[2] || 4317);
// VBLANK_HOST=0.0.0.0 para servir uma release de teste na rede local
const host = process.env.VBLANK_HOST || "127.0.0.1";

createServer(async (req, res) => {
  const caminho = decodeURIComponent(new URL(req.url, "http://x").pathname);
  const alvo = normalize(join(raiz, caminho === "/" ? "index.html" : caminho));
  if (!alvo.startsWith(raiz + sep)) { res.writeHead(403).end(); return; }
  try {
    const dados = await readFile(alvo);
    const tipo = tipos[extname(alvo)] || "application/octet-stream";
    // Range "bytes=N-": download retomável, como o GitHub faz
    const m = /^bytes=(\d+)-$/.exec(req.headers.range || "");
    if (m && Number(m[1]) < dados.length) {
      const i = Number(m[1]);
      res.writeHead(206, { "content-type": tipo, "content-range": `bytes ${i}-${dados.length - 1}/${dados.length}`, "content-length": dados.length - i }).end(dados.subarray(i));
      return;
    }
    res.writeHead(200, { "content-type": tipo, "accept-ranges": "bytes" }).end(dados);
  } catch {
    res.writeHead(404).end();
  }
}).listen(porta, host, () => console.log(`ui em http://${host}:${porta}/`));
