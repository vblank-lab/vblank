// Serve UMA pasta (só leitura) na rede local, para o launcher de teste baixar a build de lá.
//   node tools\servir-pasta.mjs <pasta> [porta] [ip]
// Escuta só no IP dado (padrão: o primeiro endereço de rede local 10.x/172.16-31.x/192.168.x) e só responde GET/HEAD
// de arquivos dentro da pasta. Nunca escuta em 0.0.0.0 e nunca sai para a internet.
import { createServer } from "node:http";
import { createReadStream, statSync } from "node:fs";
import { networkInterfaces } from "node:os";
import { resolve, join, sep, extname } from "node:path";

const pasta = resolve(process.argv[2] ?? ".");
const porta = Number(process.argv[3] ?? 8765);
const local = (ip) => /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(ip);
const ip = process.argv[4] ?? Object.values(networkInterfaces()).flat().find((i) => i && i.family === "IPv4" && !i.internal && local(i.address))?.address;
if (!ip || !local(ip)) { console.error("sem endereço de rede local para escutar (10.x, 172.16-31.x ou 192.168.x)"); process.exit(2); }
const tipos = { ".json": "application/json", ".minisig": "text/plain", ".zip": "application/zip", ".txt": "text/plain" };

createServer((req, res) => {
  if (req.method !== "GET" && req.method !== "HEAD") { res.writeHead(405).end(); return; }
  let rel;
  try { rel = decodeURIComponent(new URL(req.url, "http://x").pathname); } catch { res.writeHead(400).end(); return; }
  const alvo = resolve(join(pasta, rel));
  if (alvo !== pasta && !alvo.startsWith(pasta + sep)) { res.writeHead(403).end(); return; }
  let st; try { st = statSync(alvo); } catch { res.writeHead(404).end(); return; }
  if (!st.isFile()) { res.writeHead(404).end(); return; }
  console.log(new Date().toISOString(), req.socket.remoteAddress, req.method, rel);
  res.writeHead(200, { "content-type": tipos[extname(alvo)] ?? "application/octet-stream", "content-length": st.size });
  if (req.method === "HEAD") res.end(); else createReadStream(alvo).pipe(res);
}).listen(porta, ip, () => console.log(`servindo ${pasta} em http://${ip}:${porta}/  (Ctrl+C para parar)`));
