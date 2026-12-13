// Confere e fotografa a interface no modo demonstração, com UM Edge sem janela do começo ao fim.
//   node tools/telas.mjs prints <pasta> [idiomas] [LxA]   prints das telas principais
//   node tools/telas.mjs checar [ar,fa]                    textos cortados ou sobrepostos: todos os idiomas (ou só os da lista), todas as telas e tamanhos
//   node tools/telas.mjs navegar                           teclado, Xbox e PlayStation chegam aos mesmos lugares; animação para quando deve
//   node tools/telas.mjs gravar <pasta> [xbox|ps|teclado]  vídeo da navegação (junta com ffmpeg)
//   node tools/telas.mjs alcance                           só com setas, o foco chega a todo botão de cada tela e painel, nunca se perde, e o anel de foco aparece
//   node tools/telas.mjs desenhos                          apresentação do menu: nome de botão nunca encosta em outro, nos 6 modelos e 3 passos, e a caixa não muda de altura
// Usa só o que vem no Node (22 ou mais novo) e no Windows.
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync, mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [, , modo, ...args] = process.argv;
const aqui = import.meta.dirname, porta = 20000 + (process.pid % 9000) * 2, portaCdp = porta + 1;
const dorme = (ms) => new Promise((r) => setTimeout(r, ms));
const IDIOMAS = JSON.parse(readFileSync(join(aqui, "..", "ui", "idiomas.json"), "utf8")).map((i) => i.codigo); // todos os idiomas da lista
const TAMANHOS = ["1280x720", "800x560", "1024x768", "1920x1080", "2560x1080", "3840x2160"];
const TELAS = ["pronto", "falta_dump", "incompleto", "pasta", "gpu", "sem_rede", "baixando", "instalando", "shaders", "shaders_etapa", "primeira", "jogando", "pronto/primeira", "pronto/continua", "pronto/driver", "pronto/placa", "shaders_continua", "shaders_driver", "shaders_cache", "shaders_custo", "jogando/primeira", "pronto/duas_placas", "pronto/outra_placa", "jogando/outra_placa", "jogando/conta", "jogando/conta_ctl", "pronto/memoria", "pronto/memoria_off", "shaders/conta_prep", "shaders_driver/outra_placa",
  "pronto/novidades", "pronto/detalhes", "pronto/idiomas", "pronto/aviso", "falta_dump/erro", "pronto/atualizando",
  // o que dá errado, e os dados mais compridos que aparecem de verdade
  // Personalizado, o padrão por placa e as opções avançadas
  "pers/pers", "pers/pers_mais", "pers/pers_av?mudou=1", "pers/pers_av?gpu=nvidia&cpu=amd", "pronto/detectado?gpu=nvidia&cpu=amd&trocou=2&guardado=1", "pronto/detectado?cpu=xeon&perfil=personalizado",
  "pronto/detalhes?menu=1", "pronto/novo?menu=novo",
  // coluna esquerda da tela pronta contra o rodapé: 3 perfis, com e sem menu de mods, com e sem "ainda não testado"
  "pronto/c1?perfil=fiel&menu=1&gpu=nvidia&cpu=amd", "pronto/c2?perfil=leve", "pronto/c3?perfil=personalizado&menu=1&gpu=nvidia&cpu=amd&trocou=2&guardado=1",
  "pronto/c4?perfil=personalizado", "pronto/c5?perfil=leve&menu=1&cpu=amd", "pronto/c6?perfil=fiel&gpu=nvidia",
  // a foto do PC2 (13/12): primeira vez + notebook com duas placas + placa não testada + menu + novidades, nas três qualidades
  "pronto/primeira?perfil=fiel&menu=1&gpu=nvidia&duas=1", "pronto/primeira?perfil=personalizado&menu=1&gpu=nvidia&duas=1", "pronto/novidades?perfil=personalizado&menu=1&gpu=nvidia&duas=1&trocou=2",
  "sem_permissao/pior", "build_disco_cheio/pior", "build_antivirus", "build_relogio", "build_build_corrompida", "build_sem_build", "build_assinatura",
  "pronto?convite=1", "pronto/detalhes?convite=sim", "pronto/controles?menu=1", "pronto/suporte?convite=sim&partida=1&sup=resposta", "shaders?menu=1&convite=sim", "baixando?menu=1&convite=sim",
  "pronto/jogo_erro", "baixando/parado", "pronto/pior", "incompleto/pior", "falta_dump/pior", "baixando/pior"];

const perfil = mkdtempSync(join(tmpdir(), "vbl-edge-"));
const srv = spawn(process.execPath, [join(aqui, "servir-ui.mjs"), String(porta)], { stdio: "ignore" });
const edge = spawn(join(process.env["ProgramFiles(x86)"], "Microsoft/Edge/Application/msedge.exe"),
  ["--headless=new", `--remote-debugging-port=${portaCdp}`, `--user-data-dir=${perfil}`, "--no-first-run", "--hide-scrollbars", "--mute-audio", "about:blank"], { stdio: "ignore" });

let ws, n = 0;
const espera = new Map(), ouvintes = new Map(), erros = [];
async function ligar() {
  let alvo;
  for (let i = 0; i < 60 && !alvo; i++) {
    await dorme(250);
    try { alvo = (await (await fetch(`http://127.0.0.1:${portaCdp}/json`)).json()).find((p) => p.type === "page" && !p.url.startsWith("edge:")); } catch { /* ainda abrindo */ }
  }
  if (!alvo) throw new Error("o Edge não abriu");
  ws = new WebSocket(alvo.webSocketDebuggerUrl);
  await new Promise((ok, ruim) => { ws.onopen = ok; ws.onerror = ruim; });
  ws.onclose = () => { for (const [, ruim] of espera.values()) ruim(new Error("o navegador fechou")); espera.clear(); };
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.id) { const [ok, ruim] = espera.get(d.id); espera.delete(d.id); d.error ? ruim(new Error(d.error.message)) : ok(d.result); }
    else ouvintes.get(d.method)?.(d.params);
  };
  ouvintes.set("Runtime.exceptionThrown", (p) => erros.push(p.exceptionDetails.exception?.description || p.exceptionDetails.text));
  ouvintes.set("Runtime.consoleAPICalled", (p) => { if (p.type === "error" || p.type === "warning") erros.push(p.args.map((a) => a.value || a.description).join(" ")); });
  await cdp("Page.enable"); await cdp("Runtime.enable");
  await cdp("Emulation.setFocusEmulationEnabled", { enabled: true });
}
const cdp = (method, params = {}) => new Promise((ok, ruim) => { const id = ++n; espera.set(id, [ok, ruim]); ws.send(JSON.stringify({ id, method, params })); });
async function js(expression) {
  const r = await cdp("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
  return r.result.value;
}
async function tamanho(t) {
  const [width, height] = t.split("x").map(Number);
  await cdp("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
}
async function abrir(tela, lang = "pt-BR", mais = "", ms = 2100) {
  const [dt, extra = ""] = tela.split("?");
  const [demo, t = ""] = dt.split("/");
  mais = (extra ? "&" + extra : "") + mais;
  const carregou = new Promise((r) => ouvintes.set("Page.loadEventFired", r));
  await cdp("Page.navigate", { url: `http://127.0.0.1:${porta}/index.html?demo=${demo}&tela=${t}&lang=${lang}${mais}` });
  await carregou; await js("document.fonts.ready.then(() => 1)"); await dorme(ms);
}
async function foto(arq) { writeFileSync(arq, Buffer.from((await cdp("Page.captureScreenshot", { format: "png" })).data, "base64")); }

async function prints([pasta, idiomas = "pt-BR", tam = "1280x720", quais = ""]) {
  mkdirSync(pasta, { recursive: true });
  await tamanho(tam);
  for (const l of idiomas.split(",")) for (const t of quais ? quais.split(",") : TELAS) {
    await abrir(t, l, "", t === "baixando" || t === "shaders" ? 4300 : 2600);
    await foto(join(pasta, `${l}-${t.replace(/[/?&=]/g, "-")}${tam === "1280x720" ? "" : "-" + tam}.png`));
  }
  console.log("prints em", pasta);
}

// o robô, pose por pose: uma folha com cada ação em vários instantes (anda o relógio dele na mão)
async function mascote([pasta]) {
  mkdirSync(pasta, { recursive: true });
  await tamanho("1280x720"); await abrir("pronto", "pt-BR", "", 1600);
  await js(`(() => { const d = document.createElement("div"); d.id = "provaM"; Object.assign(d.style, { position: "fixed", inset: "0", zIndex: 99, background: "#170D24", display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: "8px", alignContent: "center" }); document.body.append(d); })()`);
  const folhas = { chegada: [["anda", .05], ["anda", .25], ["anda", .45], ["ola", .35], ["ola", .62], ["ola", 1.1]], trabalho: [["trabalha", .3], ["trabalha", .75], ["trabalha", 4.1], ["trabalha", 4.28], ["trabalha", 6.9], ["trabalha", 7.8]], fim: [["feliz", .27], ["feliz", .52], ["feliz", 1.2], ["tchau", .5], ["parado", 1], ["triste", 1]] };
  for (const [nome, poses] of Object.entries(folhas)) {
    await js(`(() => { const d = document.querySelector("#provaM"); d.replaceChildren(); for (const [e, t] of ${JSON.stringify(poses)}) { const r = Mascote.criar(d); r.palco.classList.add("on"); r.teste.parar(); if (e === "anda") { r.teste.por(-40); r.chegar(""); r.teste.avancar(t + .35); } else { r.teste.por(292); r.progresso(62); if (e === "feliz" || e === "tchau") { r.comemorar(); r.progresso(100); } r.teste.mudar("parado"); r.teste.avancar(.6); r.teste.mudar(e); r.teste.avancar(t); } } })()`);
    await dorme(500); await foto(join(pasta, `robo-${nome}.png`));
  }
}

// grava a abertura (ou qualquer tela) quadro a quadro, em tempo real: filme <pasta> "<tela?extra>" <ms> [tamanho]
async function filme([pasta, tela = "pronto?abre=1", ms = "4500", tam = "1280x720"]) {
  mkdirSync(pasta, { recursive: true });
  await tamanho(tam);
  const quadros = [];
  ouvintes.set("Page.screencastFrame", (p) => { quadros.push([p.metadata.timestamp, p.data]); cdp("Page.screencastFrameAck", { sessionId: p.sessionId }); });
  const [dt, extra = ""] = tela.split("?"), [demo, t = ""] = dt.split("/");
  await cdp("Page.startScreencast", { format: "jpeg", quality: 88, everyNthFrame: 1 });
  await cdp("Page.navigate", { url: `http://127.0.0.1:${porta}/index.html?demo=${demo}&tela=${t}&lang=pt-BR&${extra}` });
  await dorme(Number(ms)); await cdp("Page.stopScreencast");
  const t0 = quadros[0][0];
  quadros.forEach(([q, d]) => writeFileSync(join(pasta, `q${String(Math.round((q - t0) * 1000)).padStart(6, "0")}.jpg`), Buffer.from(d, "base64")));
  console.log(quadros.length, "quadros em", ms, "ms;", erros.length ? "ERROS " + [...new Set(erros)].join(" | ") : "sem erro");
}

async function checar([so = "", telasSo = ""]) {
  let total = 0; const ruins = [], quais = so && so !== "todos" ? so.split(",") : IDIOMAS; // checar ar,fa,th: só estes idiomas; o 2º argumento limita as telas (checar todos pronto/detalhes,jogando/conta)
  for (const t of telasSo ? telasSo.split(",") : TELAS) {
    await tamanho(TAMANHOS[0]); await abrir(t, "pt-BR", "", t === "baixando" || t === "shaders" ? 4300 : 2100);
    for (const l of quais) {
      await js(`usarIdioma(${JSON.stringify(l)})${t.endsWith("atualizando") ? ".then(() => passoLauncher({ fase: 'baixando', versao: '0.3.2', baixado: 3, total: 5 }))" : ""}.then(() => document.fonts.ready).then(() => 1)`);
      // a dica do rodapé no pior caso: os botões de segurar e o texto mais comprido do idioma
      if (t.includes("menu=1&convite=sim")) await js(`(() => { const p = document.querySelector("#dicaEspera p"), k = (x) => '<kbd class="tecla">' + x + "</kbd>"; p.querySelector(".ctl-teclas").innerHTML = "<small>" + t("ctl.segure") + "</small>" + ["L1", "R1", "Options"].map(k).join("+"); p.lastElementChild.textContent = ["mods", "ajustes", "abas", "fg", "pessoa", "mouse"].map((i) => t("ctl." + i)).sort((a, b) => b.length - a.length)[0]; })()`);
      if (t.endsWith("erro")) await js("recado(t('erro.dump_nao_achado'), true)");
      if (t.endsWith("conta") || t.endsWith("conta_ctl") || t.endsWith("conta_prep")) await js(`avisoConta(${t.endsWith("conta_prep")})`);
      for (const tam of TAMANHOS) {
        await tamanho(tam); await dorme(60);
        // as transições da troca de tela não contam: mede a posição final
        const r = await js("document.getAnimations().forEach((a) => { try { a.finish(); } catch (_) {} }), VBLANK_CHECAR()");
        total++;
        if (r.length) ruins.push(`${l} ${t} ${tam}: ${r.join(" | ")}`);
      }
    }
  }
  console.log(`checados: ${total}; com problema: ${ruins.length}`);
  ruins.forEach((r) => console.log(r));
  if (ruins.length) process.exitCode = 1;
}

const TECLAS = { cima: ["ArrowUp", 38], baixo: ["ArrowDown", 40], esq: ["ArrowLeft", 37], dir: ["ArrowRight", 39], ok: ["Enter", 13], voltar: ["Escape", 27] };
async function apertar(tipo, b) {
  if (tipo === "teclado") {
    const [key, windowsVirtualKeyCode] = TECLAS[b];
    await cdp("Input.dispatchKeyEvent", { type: "keyDown", key, code: key, windowsVirtualKeyCode }); await cdp("Input.dispatchKeyEvent", { type: "keyUp", key, code: key, windowsVirtualKeyCode });
  } else await js(`(window.__pad ||= VBLANK_PAD("${tipo}"))("${b}")`);
}
const ROTEIRO = ["esq", "dir", "baixo", "esq", "dir", "ok", "baixo", "baixo", "ok", "baixo", "baixo", "baixo", "baixo", "voltar", "cima", "cima", "ok"];
const onde = () => js("(() => { const e = document.activeElement; return `${e.id || e.textContent.trim().slice(0, 16)}[${perfil}]`; })()");

async function navegar() {
  await tamanho("1280x720");
  const rotas = {};
  for (const tipo of ["teclado", "xbox", "ps"]) {
    await abrir("pronto");
    const r = [];
    for (const b of ROTEIRO) { await apertar(tipo, b); await dorme(330); r.push(`${b}>${await onde()}`); }
    const glifo = await js("document.querySelector('#dicas .tecla[data-g=ok]').textContent");
    rotas[tipo] = r.join("  ");
    console.log(`${tipo} (${glifo}) tela final ${await js("document.body.dataset.tela")}\n  ${rotas[tipo]}`);
  }
  const iguais = rotas.teclado === rotas.xbox && rotas.xbox === rotas.ps;
  const anima = async () => { const a = await js("Cena.quadros"); await dorme(700); return (await js("Cena.quadros")) - a; };
  const casos = [["mesma rota nos três", iguais]];
  await abrir("pronto"); const q = await anima(); casos.push([`anima em foco (${q} quadros em 0,7 s)`, q > 4 && q < 25]);
  // ninguém mexe: o céu para devagar; qualquer tecla ou o mouse faz voltar
  await js("Cena.espera = 300"); await dorme(4500); casos.push(["para sozinha quando ninguém mexe", (await anima()) === 0]);
  await js("Cena.espera = 20000, window.dispatchEvent(new Event('pointermove'))"); casos.push(["volta quando alguém mexe", (await anima()) > 4]);
  await js("document.hasFocus = () => false, window.dispatchEvent(new Event('blur'))"); casos.push(["para sem foco", (await anima()) === 0]);
  const antes = await onde(); await apertar("xbox", "baixo"); await dorme(250); casos.push(["controle não mexe sem foco", (await onde()) === antes]);
  await js("document.hasFocus = () => true, window.dispatchEvent(new Event('focus'))"); casos.push(["volta com o foco", (await anima()) > 4]);
  await abrir("jogando"); casos.push(["para com o jogo aberto", (await anima()) === 0]);
  await cdp("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] });
  await abrir("pronto"); casos.push(["para com movimento reduzido", (await anima()) === 0]);
  await cdp("Emulation.setEmulatedMedia", { features: [] });
  // ciclo inteiro: jogar, shaders, jogo aberto, fechou; o foco tem de voltar para o Jogar
  await abrir("pronto"); const telas = [], foco = [];
  const ver = async () => { telas.push(await js("document.body.dataset.tela")); foco.push(await onde()); };
  await apertar("xbox", "ok"); await dorme(700); await ver();
  await js("terminarShaders()"); await dorme(200); await ver();
  await js("VBLANK_FIM(0)"); await dorme(500); await ver();
  casos.push([`ciclo do jogo: ${telas.join(" > ")}, foco ${foco.join(" > ")}`, telas.join() === "andamento,jogando,pronto" && foco[2] === "jogar[leve]"]);
  // fechando antes de jogar_agora responder (jogo que cai na hora)
  await abrir("pronto"); await js("document.querySelector('#jogar').click(), VBLANK_FIM(3)"); await dorme(1200);
  casos.push([`jogo que cai na hora: foco ${await onde()}, recado "${await js("document.querySelector('#estadoLinha').textContent")}"`, (await onde()) === "jogar[leve]" && await js("document.querySelector('#estadoLinha.on.erro') !== null")]);
  await js("document.querySelector('#estadoBtn').click()"); await dorme(500);
  casos.push([`recado do erro leva ao registro: foco ${await onde()}`, (await onde()).startsWith("log")]);
  // contagem real da V124l: o total cresce enquanto a lista é lida, e o ritmo muda 100 vezes
  await abrir("jogando");
  const m = (feito, total) => ({ fase: "montando", feito, total });
  const reais = [m(6, 6), m(11929, 73461), { fase: "fila", total: 83211 }, m(12004, 83712), m(12467, 83712), m(14366, 83712), m(63504, 83712), m(73154, 83712), m(83710, 83712), m(83712, 83712), { fase: "montados" }, { fase: "gravados" }];
  const vistos = await js(`VBLANK_SHADERS(${JSON.stringify(reais)})`);
  casos.push([`shaders da V124l: ${vistos.map((v) => v || "-").join(" ")}`, vistos.join() === ",,,14%,14%,17%,75%,87%,99%,99%,99%,100%"]);
  // com o custo real (patch 404): só a porcentagem, sem contagem, e nunca para trás
  const c = (feito, pct) => ({ ...m(feito, 60619), pct });
  const custo = await js(`VBLANK_SHADERS(${JSON.stringify([c(6, 0), c(2400, 12), { fase: "fila", total: 60619 }, c(2500, 31), c(2600, 30), m(2700, 60619), c(60000, 98), c(60619, 100), { fase: "montados" }, { fase: "gravados" }])})`);
  casos.push([`custo real: ${custo.map((v) => v || "-").join(" ")}`, custo.join() === ",12%,12%,31%,31%,31%,98%,99%,99%,100%"]);
  await js(`VBLANK_SHADERS(${JSON.stringify([c(2400, 12)])})`);
  casos.push(["custo real: sem contagem na tela", (await js("document.querySelector('#andA').textContent")) === ""]);
  // o tempo que falta é o que o jogo diz (resta), o mesmo do painel dele
  await js(`VBLANK_SHADERS(${JSON.stringify([{ ...c(2400, 12), resta: 780 }])})`);
  casos.push(["custo real: o tempo que falta é o do jogo", /13 min/.test(await js("restaShaders(780)"))]);
  // patch 405: o driver perdeu o cache; é aviso, não mexe no número, e não apaga um motivo mais preciso
  const texto = "document.querySelector('#andTxt').textContent", frio = { fase: "cache_frio" };
  const n2 = await js(`VBLANK_SHADERS(${JSON.stringify([c(2400, 12), frio, c(2500, 13)])})`);
  casos.push([`driver sem cache: ${n2.join(" ")}`, n2.join() === "12%,12%,13%" && (await js(texto)).startsWith("O driver perdeu o que tinha guardado")]);
  await js(`VBLANK_SHADERS(${JSON.stringify([c(2400, 12)])})`);
  casos.push(["sem a linha do 405: texto de sempre", (await js(texto)) === (await js("t('shaders.aquecer')"))]);
  await js(`shaders.aviso = "driver", passoShaders(${JSON.stringify(frio)})`);
  casos.push(["driver novo continua sendo o motivo", (await js(texto)).startsWith("Driver novo: os efeitos vão ser preparados de novo")]);
  // pela tela de verdade: o preparo começa (e o 405 chega) antes de a resposta de jogar_agora dizer o motivo
  for (const [motivo, comeco] of [["driver", "Driver novo"], ["placa", "Placa de vídeo nova"], ["", "O driver perdeu o que tinha guardado"]]) {
    await abrir("pronto");
    await js(`{ const antes = api.invoke; api.invoke = (c, a) => c !== "jogar_agora" ? antes(c, a) : (comecarShaders("aquecer"), passoShaders(${JSON.stringify(frio)}), new Promise((r) => setTimeout(() => r({ aquecimento: "aquecer", motivo: "${motivo}" }), 200))); conf.jogo_aberto = true; document.querySelector("#jogar").click(); }`);
    await dorme(700);
    const a = await js("desenharAndamento(), document.querySelector('#andTxt').textContent");
    casos.push([`motivo "${motivo}" depois do começo do preparo: ${a.slice(0, 40)}`, a.startsWith(comeco)]);
  }
  // duas placas: a tela de início diz qual vai ser usada, e se o jogo abriu em outra
  const naTela = "document.querySelector('#maquina').textContent";
  for (const [tela, diz] of [["", "AMD Radeon RX 6600M · Intel Core i7-13620H"], ["duas_placas", "AMD Radeon RX 6600M · Intel Core i7-13620H"], ["outra_placa", "O jogo abriu em outra placa de vídeo: AMD Radeon(TM) 780M"]]) {
    await abrir(tela ? `pronto/${tela}` : "pronto"); casos.push([`placa na tela (${tela || "uma só"}): ${await js(naTela)}`, (await js(naTela)) === diz]);
  }
  // Média e Máxima: nem aparecem na tela (só Fiel 1:1 e Leve), e a seta não chega a elas
  await abrir("pronto"); for (let i = 0; i < 4; i++) { await apertar("teclado", "dir"); await dorme(60); }
  casos.push(["só Fiel 1:1, Leve e Personalizado na tela", (await js("[...document.querySelectorAll('.opcao')].map((o) => o.dataset.id).join()")) === "fiel,leve,personalizado" && !/breve/i.test(await js("document.querySelector('#qualidade').textContent"))]);
  casos.push(["seta não passa da última", (await js("perfil")) === "personalizado"]);
  for (const [nome, ok] of casos) { console.log(ok ? "ok   " : "FALHA", nome); if (!ok) process.exitCode = 1; }
}

async function gravar([pasta, tipo = "xbox"]) {
  mkdirSync(pasta, { recursive: true });
  const q = join(pasta, ".quadros"); rmSync(q, { recursive: true, force: true }); mkdirSync(q);
  await tamanho("1280x720"); await abrir("pronto", "pt-BR", "", 1500);
  const quadros = []; // [arquivo, instante]
  ouvintes.set("Page.screencastFrame", (p) => {
    const arq = join(q, `${String(quadros.length).padStart(5, "0")}.jpg`);
    writeFileSync(arq, Buffer.from(p.data, "base64")); quadros.push([arq, p.metadata.timestamp]);
    cdp("Page.screencastFrameAck", { sessionId: p.sessionId });
  });
  await cdp("Page.startScreencast", { format: "jpeg", quality: 95, maxWidth: 1280, maxHeight: 720 });
  await dorme(900);
  for (const b of ROTEIRO) { await apertar(tipo, b); await dorme(b === "ok" || b === "voltar" ? 950 : 620); }
  await dorme(3000);
  await cdp("Page.stopScreencast");
  const lista = quadros.map(([a, t], i) => `file '${a.replaceAll("\\", "/")}'\nduration ${Math.max(0.01, (quadros[i + 1]?.[1] ?? t + 0.3) - t).toFixed(4)}`).join("\n");
  writeFileSync(join(q, "lista.txt"), lista);
  const ff = process.env.FFMPEG || "ffmpeg", entra = ["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i", join(q, "lista.txt")];
  const a = spawnSync(ff, [...entra, "-vf", "fps=30", "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p", join(pasta, `navegacao-${tipo}.mp4`)], { stdio: "inherit" });
  const b = spawnSync(ff, [...entra, "-vf", "fps=12,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=160:stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle", join(pasta, `navegacao-${tipo}.gif`)], { stdio: "inherit" });
  if (a.status || b.status) throw new Error("ffmpeg falhou (defina FFMPEG com o caminho dele)");
  rmSync(q, { recursive: true, force: true });
  console.log(`gravado: ${quadros.length} quadros em ${pasta}`);
}

// Apresentação do menu: o nome de um botão nunca pode cruzar outro botão, outro nome nem sair do desenho;
// e a caixa tem a mesma altura no teclado e em qualquer controle, nos 3 passos.
// passos <idiomas|todos>: os 3 passos da apresentação, teclado e controle, em cada idioma e tamanho
async function passos([idiomas = "todos"]) {
  const lista = idiomas === "todos" ? JSON.parse(readFileSync(new URL("../ui/idiomas.json", import.meta.url), "utf8")).map((i) => i.codigo) : idiomas.split(",");
  let n = 0, ruim = 0;
  for (const l of lista) {
    await abrir("pronto", l, "&menu=1", 1500);
    for (const [w, h] of [[1280, 720], [800, 560]]) {
      await tamanho(`${w}x${h}`);
      for (const [modo, fam] of [["teclado", "xbox"], ["controle", "xbox"], ["controle", "ps5"]]) for (const p of [1, 2, 3]) {
        const r = await js(`(async () => { Apresenta.fechar(); Apresenta.abrir({ modo: "${modo}", fam: "${fam}", passo: ${p} }); await new Promise((r) => setTimeout(r, 260)); return JSON.stringify(VBLANK_CHECAR()); })()`);
        n++; const v = JSON.parse(r || '["sem resposta"]'); if (v.length) { ruim++; console.log(l, modo, fam, p, `${w}x${h}:`, v.slice(0, 3).join(" | ")); }
      }
    }
  }
  console.log("passos checados:", n, "com problema:", ruim);
}

async function desenhos() {
  const FAMILIAS = ["xbox", "ps4", "ps5", "switch", "8bitdo", "generico"], falhas = [];
  let n = 0;
  for (const tam of TAMANHOS) {
    await tamanho(tam);
    await abrir("pronto", "pt-BR", "&menu=1", 1500);
    const r = await js(`(async () => {
      const R = (e) => e.getBoundingClientRect(), cruza = (a, b) => a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5;
      const dorme = (ms) => new Promise((ok) => setTimeout(ok, ms));
      const ruins = [], alturas = {};
      const abrirCom = async (modo, fam, passo) => {
        Apresenta.fechar(); Apresenta.abrir({ modo, fam, passo });
        await dorme(90); document.getAnimations().forEach((a) => { try { a.finish(); } catch (_) {} }); await dorme(30);
      };
      for (const fam of ${JSON.stringify(FAMILIAS)}) for (const passo of [1, 2, 3]) {
        await abrirCom("controle", fam, passo);
        const nomes = [...document.querySelectorAll(".rot.vis .rot-txt")].map((g) => [g.parentNode.dataset.r, R(g)]);
        const partes = [...document.querySelectorAll("#aprDes .p .forma, #aprDes .corpo")].map((e) => [e.closest(".p")?.dataset.p || "corpo", R(e)]);
        const cx = R(document.querySelector(".apr-desenho")), svg = R(document.querySelector("#aprDes svg"));
        const esperado = passo === 1 ? 3 : passo === 2 ? 5 : 0;
        if (nomes.length !== esperado) ruins.push(fam + " p" + passo + ": " + nomes.length + " nomes visíveis, esperava " + esperado);
        for (const [id, a] of nomes) {
          for (const [p, b] of partes) if (cruza(a, b)) ruins.push(fam + " p" + passo + ": nome " + id + " cruza o botão " + p);
          for (const [id2, b] of nomes) if (id2 > id && cruza(a, b)) ruins.push(fam + " p" + passo + ": nome " + id + " cruza o nome " + id2);
          if (a.left < svg.left - 1 || a.right > svg.right + 1 || a.top < svg.top - 1 || a.bottom > svg.bottom + 1) ruins.push(fam + " p" + passo + ": nome " + id + " fora do desenho");
          if (a.width < 4 || a.height < 4) ruins.push(fam + " p" + passo + ": nome " + id + " sem tamanho");
        }
        // todo botão do miolo fica inteiro dentro do contorno do corpo (testa o contorno de cada forma contra o preenchimento do corpo)
        if (passo === 1) {
          const corpo = document.querySelector("#aprDes .corpo"), sv = document.querySelector("#aprDes svg");
          for (const g of document.querySelectorAll("#aprDes .p")) {
            if (["lt", "rt", "lb", "rb"].includes(g.dataset.p)) continue;
            const f = g.querySelector(".forma"); if (!f) continue;
            const pts = [], M = sv.getScreenCTM().inverse().multiply(f.getScreenCTM()), pt = (x, y) => { const q = sv.createSVGPoint(); q.x = x; q.y = y; const t = q.matrixTransform(M); pts.push([t.x, t.y]); };
            if (f.tagName === "circle") { const cx = +f.getAttribute("cx") || 0, cy = +f.getAttribute("cy") || 0, r = +f.getAttribute("r"); for (let a = 0; a < 16; a++) pt(cx + r * Math.cos(a * Math.PI / 8), cy + r * Math.sin(a * Math.PI / 8)); }
            else if (f.tagName === "rect") { const x = +f.getAttribute("x"), y = +f.getAttribute("y"), w = +f.getAttribute("width"), h = +f.getAttribute("height"); for (const [u, v] of [[0, 0], [1, 0], [0, 1], [1, 1], [.5, 0], [.5, 1], [0, .5], [1, .5]]) pt(x + u * w, y + v * h); }
            for (const [x, y] of pts) { const q = sv.createSVGPoint(); q.x = x; q.y = y; if (!corpo.isPointInFill(q)) { ruins.push(fam + ": botão " + g.dataset.p + " passa do contorno do corpo em (" + Math.round(x) + "," + Math.round(y) + ")"); break; } }
          }
        }
        // o que a tela pede de verdade: o que o passo cita está aceso (alvo) e tem nome
        const alvos = [...document.querySelectorAll("#aprDes .p.alvo")].map((e) => e.dataset.p);
        if (passo === 3 && alvos.length) ruins.push(fam + " p3: botão em destaque no último passo");
        if (passo === 1 && !["lb", "rb", "menu"].every((b) => alvos.includes(b))) ruins.push(fam + " p1: LB, RB e Menu não estão em destaque");
        alturas["c-" + fam + "-" + passo] = Math.round(R(document.querySelector(".apr-caixa")).height);
      }
      for (const passo of [1, 2, 3]) { await abrirCom("teclado", undefined, passo); alturas["t-" + passo] = Math.round(R(document.querySelector(".apr-caixa")).height); }
      const hs = new Set(Object.values(alturas));
      if (hs.size > 1) ruins.push("a caixa muda de altura: " + JSON.stringify(alturas));
      Apresenta.fechar();
      return ruins;
    })()`);
    n += FAMILIAS.length * 3;
    r.forEach((x) => falhas.push(`${tam} ${x}`));
  }
  console.log(`desenhos checados: ${n} (modelo x passo x tamanho); com problema: ${falhas.length}`);
  falhas.forEach((f) => console.log("FALHA", f));
  if (falhas.length) process.exitCode = 1;
}

// Navegação por controle e teclado, do começo ao fim: em cada tela (e em cada painel aberto), partindo do foco inicial
// e usando só as quatro setas (a mesma função `mover` do controle), todo item focável é alcançado; o foco nunca cai
// no corpo da página; e todo item mostra o anel de foco (opacidade 1 depois da transição).
async function alcance() {
  const PAINEIS = [["", ""], ["pronto", "detalhes"], ["pronto", "idiomas"], ["pronto", "controles"], ["pronto", "suporte"]];
  const falhas = []; let n = 0;
  await tamanho("1280x720");
  for (const t of TELAS) {
    await abrir(t, "pt-BR", "&menu=1", 1900);
    const r = await js(`(async () => {
      const dorme = (ms) => new Promise((ok) => setTimeout(ok, ms));
      const ruins = [], id = (e) => e.id || (e.className + ":" + e.textContent.trim().slice(0, 18));
      if (document.activeElement === document.body) focarTela();
      await dorme(60);
      const todos = focaveis();
      if (!todos.length) return ["nada focável nesta tela"];
      const visto = new Set(), fila = [document.activeElement.classList.contains("f") ? document.activeElement : todos[0]];
      while (fila.length) {
        const e = fila.shift();
        if (visto.has(e)) continue;
        visto.add(e); e.focus({ preventScroll: true });
        for (const d of ["cima", "baixo", "esq", "dir"]) {
          e.focus({ preventScroll: true }); mover(d);
          const novo = document.activeElement;
          if (novo === document.body) ruins.push("foco caiu no corpo saindo de " + id(e) + " para " + d);
          else if (novo.classList.contains("f") && !visto.has(novo)) fila.push(novo);
        }
      }
      for (const e of todos) {
        if (!visto.has(e)) ruins.push("inalcançável só com setas: " + id(e));
        e.focus({ preventScroll: true });
        document.getAnimations().forEach((a) => { try { a.finish(); } catch (_) {} });
        const c = getComputedStyle(e, "::after"), cs = getComputedStyle(e);
        const anel = (c.content !== "none" && parseFloat(c.opacity) > 0.9 && parseFloat(c.borderTopWidth) >= 1.5) || cs.boxShadow !== "none";
        if (!anel) ruins.push("sem anel de foco: " + id(e));
        const r = e.getBoundingClientRect();
        if (r.width < 32 || r.height < 32) ruins.push("alvo pequeno (" + Math.round(r.width) + "x" + Math.round(r.height) + "): " + id(e));
      }
      return ruins;
    })()`);
    n++; r.forEach((x) => falhas.push(`${t}: ${x}`));
  }
  // painéis abertos: o foco fica preso dentro dele, chega a tudo, e voltar fecha e devolve o foco
  for (const [t, p] of PAINEIS.slice(1)) {
    await abrir(t, "pt-BR", p === "suporte" ? "&menu=1&convite=sim&partida=1&sup=resposta" : "&menu=1", 1700);
    const abre = { detalhes: "abrirDetalhes()", idiomas: "abrirIdiomas()", controles: "$('#menuBtn').click()", suporte: "$('#supBtn').click()" }[p];
    await js(abre + ", 0"); await dorme(500);
    const r = await js(`(async () => {
      const ruins = [], id = (e) => e.id || (e.className + ":" + e.textContent.trim().slice(0, 18));
      if (!painelAberto()) return ["painel não abriu"];
      const todos = focaveis(), visto = new Set(), fila = [document.activeElement.classList.contains("f") ? document.activeElement : todos[0]];
      while (fila.length) { const e = fila.shift(); if (visto.has(e)) continue; visto.add(e); for (const d of ["cima", "baixo", "esq", "dir"]) { e.focus({ preventScroll: true }); mover(d); const novo = document.activeElement; if (novo === document.body) ruins.push("corpo"); else if (!painel.contains(novo)) ruins.push("o foco saiu do painel para " + id(novo)); else if (novo.classList.contains("f") && !visto.has(novo)) fila.push(novo); } }
      for (const e of todos) if (!visto.has(e)) ruins.push("inalcançável: " + id(e));
      voltar(); await new Promise((ok) => setTimeout(ok, 400));
      if (painelAberto()) ruins.push("voltar não fechou o painel");
      if (document.activeElement === document.body) ruins.push("depois de fechar o foco está no corpo");
      return ruins;
    })()`);
    n++; r.forEach((x) => falhas.push(`painel ${p}: ${x}`));
  }
  console.log(`alcance: ${n} telas e painéis; com problema: ${falhas.length}`);
  falhas.forEach((f) => console.log("FALHA", f));
  if (falhas.length) process.exitCode = 1;
}

try {
  await ligar();
  await ({ prints, mascote, filme, checar, navegar, gravar, desenhos, alcance, passos }[modo] || (() => { throw new Error("use: prints, checar, navegar, gravar, desenhos ou alcance"); }))(args);
  if (erros.length) { console.log("erros da página:", [...new Set(erros)].join("\n")); process.exitCode = 1; }
} catch (e) { console.error(e); process.exitCode = 1; } finally {
  try { await Promise.race([cdp("Browser.close"), dorme(1500)]); } catch { /* já fechou */ }
  edge.kill(); srv.kill(); await dorme(600);
  try { rmSync(perfil, { recursive: true, force: true }); } catch { /* o Windows ainda segura algum arquivo */ }
  process.exit();
}
