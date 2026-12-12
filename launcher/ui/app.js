// vblank.lab launcher — tela de início de console: uma coisa por vez, e tudo certo = só jogar.
// Nada de innerHTML com dados: tudo entra por textContent.
// Mouse, teclado e controle (Gamepad API: Xbox, PlayStation e genéricos) navegam pelo mesmo foco.
"use strict";

const T = window.__TAURI__;
const api = T ? { invoke: T.core.invoke, listen: T.event.listen } : window.VBLANK_DEMO;
const janelaTauri = T && T.window ? T.window.getCurrentWindow() : null;
const $ = (s) => document.querySelector(s);
const reduzir = matchMedia("(prefers-reduced-motion: reduce)");

// a lista de idiomas (nome na própria língua e se lê da direita para a esquerda) vem de idiomas.json, a mesma do núcleo
const NOMES = {}, RTL = new Set();
let IDIOMAS = [];
async function lerIdiomas() {
  try { IDIOMAS = await (await fetch("idiomas.json")).json(); } catch (_) { IDIOMAS = [{ codigo: "pt-BR", nome: "Português (Brasil)" }, { codigo: "en", nome: "English" }]; }
  IDIOMAS.forEach((i) => { NOMES[i.codigo] = i.nome; if (i.rtl) RTL.add(i.codigo); });
}
// Só estes aparecem. Média e Máxima seguem nos dados e no núcleo (perfis.rs), escondidas até serem validadas.
const LIBERADOS = ["fiel", "leve"]; // o mesmo de perfis::DISPONIVEIS no núcleo, que recusa os outros
const ORDEM = ["pasta", "dump", "completo", "build", "gpu", "upscaler", "disco", "memoria", "controle"];
const SEM_ALARDE = ["upscaler", "controle"]; // informam, mas não viram "com avisos" na tela de início

let dic = {}, reserva = {};
let ini = null, conf = null, perfil = null, progresso = null, tentouAuto = false, jaAutojogou = false, abrindoJogo = false;
let shaders = null; // { tipo, passo, inicio, total, pct } enquanto os shaders são montados
const vel = { t: 0, bytes: 0, bps: 0, desde: 0 };

// ---------------------------------------------------------------- idioma
async function lerIdioma(l) {
  try { const r = await fetch(`i18n/${l}.json`); return r.ok ? r.json() : {}; } catch (_) { return {}; }
}
async function usarIdioma(l) {
  dic = await lerIdioma(l);
  document.documentElement.lang = l;
  document.documentElement.dir = RTL.has(l) ? "rtl" : "ltr";
  document.querySelectorAll("[data-t]").forEach((el) => (el.textContent = t(el.dataset.t)));
  document.querySelectorAll("[data-t-aria]").forEach((el) => el.setAttribute("aria-label", t(el.dataset.tAria)));
  $("#idiomaNome").textContent = NOMES[l] || l;
  desenharFaq();
  desenharSom();
  desenharDicas();
  desenharDicaMenu();
  Apresenta.idioma();
  if (conf) desenhar();
}
function t(k, vars) {
  let s = dic[k] ?? reserva[k] ?? k;
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, n) => (vars[n] ?? m));
  return s;
}
const num = (n, casas = 0) => n.toLocaleString(document.documentElement.lang, { minimumFractionDigits: casas, maximumFractionDigits: casas });
function fmtTempo(s) {
  s = Math.max(0, Math.round(s));
  const m = Math.floor(s / 60), ss = String(s % 60).padStart(2, "0");
  return m >= 60 ? `${Math.floor(m / 60)}:${String(m % 60).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

// ---------------------------------------------------------------- som de interface (desligado por padrão)
let somLigado = localStorage.getItem("vblank.som") === "1", audio = null;
function bip(tipo) {
  if (!somLigado) return;
  try {
    audio = audio || new AudioContext();
    const o = audio.createOscillator(), g = audio.createGain(), agora = audio.currentTime;
    o.type = "sine"; o.frequency.setValueAtTime({ mover: 660, ok: 880, voltar: 440 }[tipo] || 660, agora);
    g.gain.setValueAtTime(0.0001, agora);
    g.gain.exponentialRampToValueAtTime(0.06, agora + 0.008);
    g.gain.exponentialRampToValueAtTime(0.0001, agora + 0.07);
    o.connect(g).connect(audio.destination); o.start(agora); o.stop(agora + 0.08);
  } catch (_) {}
}
function desenharSom() {
  const b = $("#somBtn");
  b.textContent = t(somLigado ? "som.ligado" : "som.desligado");
  b.setAttribute("aria-checked", String(somLigado));
}

// ---------------------------------------------------------------- comandos e recados
async function chamar(cmd, args) {
  try {
    return await api.invoke(cmd, args);
  } catch (e) {
    const c = (e && e.codigo) || "generico", k = `erro.${c}`, tem = t(k) !== k;
    recado(t(tem ? k : "erro.generico"), true, !tem || c === "generico" || c === "iniciar");
    throw e;
  }
}
let tRecado = null;
// comRegistro: a explicação está em Detalhes, então o recado fica na tela com um botão que leva até ela
function recado(txt, erro, comRegistro, fixo) {
  const el = $("#estadoLinha"), b = $("#estadoBtn");
  clearTimeout(tRecado);
  if (txt) { $("#estadoMsg").textContent = txt; b.hidden = !comRegistro; }
  else if (document.activeElement === b) focarTela();
  el.classList.toggle("on", !!txt);
  el.classList.toggle("erro", !!erro);
  if (!fixo) el.classList.remove("conta");
  if (txt && !comRegistro && fixo !== "sempre") tRecado = setTimeout(() => el.classList.remove("on"), fixo ? 60000 : erro ? 12000 : 6000);
}

const item = (id) => conf.checklist.itens.find((i) => i.id === id);

let confTxt = "";
async function conferir(rotina) {
  const nova = await api.invoke("conferir"), txt = JSON.stringify(nova);
  if (rotina === true && txt === confTxt) return; // nada mudou: não redesenha
  conf = nova; confTxt = txt;
  if (!perfil) perfil = LIBERADOS.includes(ini.perfil) ? ini.perfil : conf.recomendado;
  desenhar();
  autoBaixar();
}
function comecarDownload() {
  api.invoke("baixar_build");
  Object.assign(vel, { t: 0, bytes: 0, bps: 0, desde: 0 });
  progresso = { fase: "baixando", pct: 0, baixado: 0, total: 0 };
  clearInterval(tEspera);
  tEspera = setInterval(() => (progresso ? telaAtual === "andamento" && desenharAndamento() : clearInterval(tEspera)), 1000);
}
let tEspera = null;
function autoBaixar() {
  if (!tentouAuto && item("pasta").estado === "ok" && item("build").texto === "chk.build.falta") {
    tentouAuto = true;
    comecarDownload();
    desenhar();
  }
}

// ---------------------------------------------------------------- o próximo passo (um só, na ordem que faz sentido)
function proximoPasso() {
  const ruim = (id) => { const i = item(id); return i && i.estado === "erro" ? i : null; };
  let i;
  const mudar = ["acao.mudar", () => chamar("mudar_raiz")];
  if ((i = ruim("pasta"))) return { id: "pasta2", tit: "passo.pasta", item: i, acoes: [mudar, ["acao.tentar", () => chamar("criar_pasta")]] };
  if (item("pasta").estado !== "ok") return { id: "pasta", tit: "passo.pasta", item: item("pasta"), acoes: [["acao.criar", () => chamar("criar_pasta")], mudar] };
  if ((i = ruim("gpu"))) return { id: "gpu", tit: "passo.gpu", item: i, acoes: [["acao.tentar", async () => {}]] };
  if ((i = ruim("dump"))) return { id: "dump", tit: "passo.dump", txt: "passo.dump.txt", item: i, acoes: [["acao.escolher_pasta", () => chamar("escolher_dump")], ["acao.abrir_dump", () => chamar("abrir", { qual: "dump" })]] };
  if ((i = ruim("completo"))) return { id: "completo", tit: "passo.completo", item: i, acoes: [["acao.abrir_jogo", () => chamar("abrir", { qual: "dump" })], ["acao.escolher_outra", () => chamar("escolher_dump")]] };
  if (!progresso && (i = ruim("build"))) {
    const c = i.dados.codigo, refazer = c === "build_corrompida", baixar = [refazer ? "acao.baixar_de_novo" : "acao.tentar", async () => comecarDownload()];
    const local = c === "disco_cheio" || c === "sem_permissao"; // nesses, o que resolve é mudar de lugar
    return { id: `build-${c || "rede"}`, tit: refazer ? "passo.build.refazer" : c === "sem_build" ? "passo.sem_build" : "passo.build", item: i, acoes: local ? [baixar, mudar] : [baixar] };
  }
  return null;
}

function qualTela(passo) {
  if (shaders) return "andamento";
  if (conf.jogo_aberto) return "jogando";
  if (passo) return "passo";
  return conf.checklist.pode_jogar && !progresso ? "pronto" : "andamento";
}

// ---------------------------------------------------------------- desenho
function botao(classe, rotulo, acao) {
  const b = document.createElement("button");
  b.className = `f ${classe}`;
  b.textContent = rotulo;
  b.addEventListener("click", async () => {
    b.disabled = true;
    try { await acao(); } catch (_) {} finally { b.disabled = false; await conferir(); if (document.activeElement === document.body) focarTela(); }
  });
  return b;
}

const junta = (...chaves) => chaves.map((k) => t(k)).join(/^(ja|zh)/.test(document.documentElement.lang) ? "" : " "); // chinês e japonês não usam espaço
const MOTIVOS = { driver: "refazer.driver", placa: "refazer.placa", cache: "refazer.cache", conta: "refazer.conta" }; // por que compila tudo de novo
let jogoPrimeira = false; // partida que começou com o preparo da primeira vez
// O jogo para na escolha de conta e espera uma tecla (uns 45 s depois de Jogar). Sem aviso isso parece travamento.
// Mostra o botão do aparelho que a pessoa está usando; sem saber qual é, os dois.
let contaNaTela = false;
function textoConta() {
  if (entrada === "teclado") return t("jogar.conta.tec");
  if (entrada !== "mouse") return t("jogar.conta.ctl", { botao: Disp.nomes(entrada).ok });
  return t("jogar.conta.ambos");
}
// `sempre`: na primeira vez o preparo dos efeitos dura minutos e a escolha de conta só vem DEPOIS dele (o log do larp
// só libera a entrada do jogo quando todos os efeitos ficam prontos: "the title gets its input"), então o aviso
// fica na tela durante o preparo, até o launcher dormir ou o jogo fechar.
// Na tela do preparo o aviso entra no próprio texto da tela (o topo dela tem o número grande); nas outras, vai no recado.
function avisoConta(sempre) {
  contaNaTela = true;
  const prep = $("#contaPrep");
  if (shaders) { prep.textContent = textoConta(); prep.hidden = false; recado(""); return; }
  prep.hidden = true;
  recado(textoConta(), false, false, sempre ? "sempre" : true); $("#estadoLinha").classList.add("conta");
}
function tirarAvisoConta() { $("#contaPrep").hidden = true; $("#estadoLinha").classList.remove("conta"); if (contaNaTela) { contaNaTela = false; recado(""); } }
let telaAtual = "abrindo", passoAtual = "";
let jogoPerfil = null, jogoCaiu = false; // qualidade do jogo aberto por esta janela (null: não fomos nós)
function desenhar() {
  const passo = proximoPasso(), tela = qualTela(passo);
  const mudou = tela !== telaAtual || (tela === "passo" && passo.id !== passoAtual);
  desenharQualidade();
  if (passo) desenharPasso(passo);
  if (tela === "andamento") desenharAndamento();
  // antes de começar: a primeira vez demora, e quem fechou no meio não perdeu nada
  const pr = (conf.preparo || {})[perfil];
  $("#prontoTxt").textContent = pr === "primeira" ? `${t("primeira.tit")}\n${junta("primeira.tempo", "primeira.mundo")}` : pr === "continua" ? `${t("continua.tit")}\n${junta("continua.txt", "primeira.mundo")}` : MOTIVOS[pr] ? `${t(MOTIVOS[pr])}\n${junta("refazer.tempo", "primeira.mundo")}` : "";
  const outra = conf.outra_placa ? t("placa.outra", { nome: conf.outra_placa }) : "";
  // com uma placa só não há o que escolher, e o nome fica em Detalhes
  $("#prontoPlaca").textContent = outra || (conf.gpu && conf.gpu.outras ? t("placa.usada", { nome: conf.gpu.nome }) : "");
  if (tela === "jogando") {
    $("#jogPlaca").textContent = outra;
    const d = item("build").dados;
    $("#jogMundo").textContent = jogoPrimeira ? t("primeira.mundo") : "";
    $("#jogPerfil").textContent = jogoPerfil ? t(`qual.${jogoPerfil}.nome`) : "";
    $("#jogBuild").textContent = jogoPerfil && d.versao ? t("build.versao", d) : "";
  }
  if (tela !== telaAtual) {
    telaAtual = tela;
    document.body.dataset.tela = tela;
    document.querySelectorAll(".tela").forEach((s) => { const on = s.dataset.id === tela; s.classList.toggle("on", on); s.inert = !on; });
  }
  passoAtual = passo ? passo.id : "";
  desenharCena(passo);
  desenharPe(passo);
  desenharDetalhes();
  desenharAviso();
  desenharMenuMods();
  viverCena();
  if (mudou && !painelAberto()) focarTela();
  if (ini.autojogar && tela === "pronto" && !jaAutojogou) { jaAutojogou = true; setTimeout(() => $("#jogar").click(), 400); }
}

function focarTela() {
  const s = document.querySelector(".tela.on");
  const alvo = s && s.querySelector(".f:not(:disabled)");
  (alvo || $("#estado")).focus({ preventScroll: true });
}

function desenharPasso(p) {
  $("#passoTit").textContent = t(p.tit);
  $("#passoTxt").textContent = t(p.txt || p.item.texto, { raiz: conf.raiz, dump: conf.dump, ...p.item.dados });
  const box = $("#passoAcoes"), chave = `${p.id}|${document.documentElement.lang}`;
  if (box.dataset.chave === chave) return; // não recria: o foco não se perde
  const tinhaFoco = box.contains(document.activeElement);
  box.dataset.chave = chave;
  box.replaceChildren(...p.acoes.map(([k, fn], i) => botao(i ? "secundaria" : "principal", t(k), fn)));
  if (tinhaFoco) box.firstElementChild.focus();
}

function desenharQualidade() {
  const box = $("#qualidade");
  if (!box.childElementCount) {
    LIBERADOS.forEach((id) => {
      const o = document.createElement("span");
      o.className = "opcao";
      o.setAttribute("role", "radio");
      o.dataset.id = id;
      o.append(document.createElement("span"));
      o.addEventListener("click", () => escolher(id));
      box.append(o);
    });
  }
  box.querySelectorAll(".opcao").forEach((o) => {
    o.setAttribute("aria-checked", String(o.dataset.id === perfil));
    o.firstElementChild.textContent = t(`qual.${o.dataset.id}.nome`);
  });
  $("#qualDesc").textContent = t(`qual.${perfil}.desc`);
}
function escolher(id) {
  if (id === perfil) return;
  perfil = id;
  api.invoke("definir", { idioma: null, perfil: id });
  desenharQualidade();
}
function trocarQualidade(dir) {
  // da direita para a esquerda a lista se espelha: a seta da direita volta um
  const i = LIBERADOS.indexOf(perfil) + ((dir === "dir") !== (document.documentElement.dir === "rtl") ? 1 : -1);
  if (i >= 0 && i < LIBERADOS.length) { escolher(LIBERADOS[i]); bip("mover"); }
}

// baixando, instalando ou preparando shaders. Só aparece número que foi medido.
function desenharAndamento() {
  let n = "", tit, a = "", b = "", c = "", txt = "", pct = null;
  if (shaders) {
    const p = shaders.passo || {};
    tit = t("shaders.titulo");
    txt = shaders.aviso === "continua" ? junta("continua.txt", "primeira.mundo") : MOTIVOS[shaders.aviso] ? junta(MOTIVOS[shaders.aviso], "refazer.tempo", "primeira.mundo") : shaders.tipo === "aquecer" ? t("shaders.aquecer") : junta("primeira.tempo", "primeira.mundo");
    if (conf.outra_placa) txt = `${t("placa.outra", { nome: conf.outra_placa })}\n${txt}`; // quem espera o preparo precisa saber já
    if (p.fase === "montando" && shaders.custo) {
      if (shaders.pct > 0) pct = shaders.pct; // nos primeiros segundos a lista ainda está chegando
      else a = t("shaders.abrindo");
      const min = faltaShaders();
      if (min) c = t("tempo.restante", { tempo: `~${min.toLocaleString(document.documentElement.lang, { style: "unit", unit: "minute", unitDisplay: "short" })}` });
    } else if (p.fase === "montando") {
      pct = shaders.pct;
      a = t("shaders.contagem", { feito: num(p.feito), total: num(p.total) });
    } else {
      if (p.fase === "fila") a = t("shaders.montando", { total: num(p.total) });
      else if (p.fase === "montados" || p.fase === "gravados") { a = t("shaders.gravando"); pct = p.fase === "gravados" ? 100 : 99; } // o fim de verdade é "preload done"
      else if (shaders.tipo === "aquecer") a = t("shaders.abrindo");
    }
    // só o tempo já passado: o ritmo vai de 60 a 10.000 por segundo, e qualquer previsão seria chute
    b = t("shaders.tempo", { tempo: fmtTempo((performance.now() - shaders.inicio) / 1000) });
  } else {
    const p = progresso || { fase: "conferindo" };
    if (p.fase === "baixando") {
      tit = t("baixando.titulo");
      if (p.total > 0) {
        pct = Math.floor((p.baixado * 100) / p.total);
        a = t("baixando.tamanho", { feito: num(p.baixado / 1048576), total: num(p.total / 1048576) });
        if (vel.t && performance.now() - vel.t > 5000) b = t("baixando.esperando"); // nada chega há 5 s: não finge velocidade
        else if (vel.bps > 0) {
          b = `${num(vel.bps / 1048576, 1)} MB/s`;
          if (vel.t - vel.desde >= 900) c = t("tempo.restante", { tempo: fmtTempo((p.total - p.baixado) / vel.bps) });
        }
      }
      const nov = conf.build_nova;
      txt = nov && nov.notas ? nov.notas : "";
    } else {
      tit = t(p.fase === "conferindo" && !progresso ? "estado.conferindo" : "instalando.titulo");
      a = p.fase === "conferindo" && progresso ? t("chk.build.conferindo") : "";
    }
  }
  if (pct !== null) n = `${pct}%`;
  $("#andNum").textContent = n;
  $("#andTit").textContent = tit;
  $("#andA").textContent = a; $("#andB").textContent = b; $("#andC").textContent = c;
  $("#andTxt").textContent = txt;
  $("#andTxt").classList.toggle("longo", !!shaders); // o texto do preparo dos shaders é explicação: não corta; as novidades cortam em 5 linhas
  const barra = $("#andBarra");
  if (pct === null) barra.removeAttribute("aria-valuenow"); else barra.setAttribute("aria-valuenow", pct);
  barra.firstElementChild.style.transform = `scaleX(${(pct ?? 100) / 100})`;
  return pct;
}

// a cena acompanha: noite quando falta algo, o sol sobe com o progresso, pôr do sol quando está pronto
function desenharCena(passo) {
  if (telaAtual === "pronto") return Cena.mostrar(1, null);
  if (telaAtual === "jogando") return Cena.mostrar(0.3, null);
  if (telaAtual === "passo") return Cena.mostrar(passo && (passo.id === "gpu" || passo.id.startsWith("build")) ? 0.12 : 0.34, null);
  const pct = $("#andBarra").getAttribute("aria-valuenow");
  if (pct === null) Cena.mostrar(0.5, "indefinido");
  else Cena.mostrar(0.3 + 0.6 * (pct / 100), pct / 100);
}
// animação só com a janela na frente e o jogo fechado: a placa é do jogo
function viverCena() {
  Cena.viver(document.hasFocus() && !document.hidden && !reduzir.matches && !(conf && conf.jogo_aberto && !shaders));
}

function desenharPe(passo) {
  const est = $("#estado"), txt = $("#estadoTxt");
  const avisos = conf.checklist.itens.filter((i) => i.estado === "aviso" && !SEM_ALARDE.includes(i.id)).length;
  let e = "", s = t("detalhes");
  if (telaAtual === "pronto") { e = avisos ? "aviso" : "ok"; s = t(avisos ? "estado.avisos" : "estado.pronto"); }
  else if (passo && progresso) { e = "anda"; s = t("estado.baixando", { pct: progresso.pct || 0 }); }
  est.dataset.e = e;
  txt.textContent = s;
  const b = item("build");
  $("#versao").textContent = telaAtual === "pronto" && b.dados.versao ? t("build.versao", b.dados) : "";
  const nov = conf.build_nova, tem = !!(nov && nov.notas);
  const btn = $("#novidadesBtn");
  btn.hidden = !(tem && telaAtual === "pronto");
  if (tem) {
    btn.textContent = t("novidades.titulo", { versao: nov.versao });
    $("#novidadesTit").textContent = t("novidades.titulo", { versao: nov.versao });
    $("#novidadesTxt").textContent = nov.notas;
  }
  $("#novidades").hidden = !tem;
}

const ICONES = {
  ok: "M3.5 10.8l4.2 4.2 8.8-9.6", erro: "M5 5l10 10M15 5L5 15", aviso: "M10 3.5v8M10 14.6v2.4", info: "M4.5 10h11", pendente: "M10 4v6l4 2.4",
};
function icone(estado) {
  const ns = "http://www.w3.org/2000/svg", s = document.createElementNS(ns, "svg"), p = document.createElementNS(ns, "path");
  s.setAttribute("viewBox", "0 0 20 20"); s.setAttribute("aria-hidden", "true");
  p.setAttribute("d", ICONES[estado] || ICONES.info); p.setAttribute("fill", "none"); p.setAttribute("stroke", "currentColor"); p.setAttribute("stroke-width", "2.3");
  s.append(p);
  return s;
}
function desenharDetalhes() {
  const ctx = { raiz: conf.raiz, dump: conf.dump, livre: conf.livre_gb ?? "?" };
  const dados = ORDEM.map(item).filter(Boolean).map((it) => {
    let { estado, texto } = it;
    const d = { ...ctx, ...it.dados };
    if (it.id === "build" && progresso && estado !== "ok") { estado = "pendente"; texto = progresso.fase === "baixando" ? "chk.build.baixando" : `chk.build.${progresso.fase}`; d.pct = progresso.pct; }
    const acoes = [];
    if (it.id === "dump") {
      acoes.push([estado === "ok" ? "acao.escolher_outra" : "acao.escolher_pasta", () => chamar("escolher_dump")]);
      if (estado === "ok" && conf.dump_externo) acoes.push(["acao.usar_padrao", () => chamar("usar_dump_padrao")]);
    }
    return { id: it.id, estado, tit: t(`chk.${it.id}.titulo`), frase: t(texto, d), acoes };
  });
  const ul = $("#lista"), chave = JSON.stringify(dados) + document.documentElement.lang;
  if (ul.dataset.chave !== chave) {
    const i = [...ul.querySelectorAll("button")].indexOf(document.activeElement);
    ul.dataset.chave = chave;
    ul.replaceChildren(...dados.map((d) => {
      const li = document.createElement("li"), div = document.createElement("div"), b = document.createElement("b"), p = document.createElement("p");
      li.className = `linha ${d.estado}`;
      b.textContent = d.tit; p.textContent = d.frase;
      div.append(b, p); li.append(icone(d.estado), div);
      if (d.acoes.length) {
        const btns = document.createElement("div");
        btns.className = "btns";
        btns.append(...d.acoes.map(([k, fn]) => botao("btn", t(k), fn)));
        li.append(btns);
      }
      return li;
    }));
    if (i >= 0) (ul.querySelectorAll("button")[i] || $("#fecharDetalhes")).focus({ preventScroll: true });
  }
  const g = conf.gpu;
  $("#infoGpu").textContent = g ? t("avancado.gpu", { nome: g.nome, driver: g.driver || "?", vram: Math.round(g.vram_mb / 1024) }) : "";
  $("#infoPastas").textContent = conf.raiz;
}
function desenharFaq() {
  const box = $("#faq"), abertos = [...box.querySelectorAll("details")].map((d) => d.open);
  box.replaceChildren(...Array.from({ length: 10 }, (_, i) => {
    const d = document.createElement("details"), s = document.createElement("summary"), p = document.createElement("p");
    s.className = "f"; s.textContent = t(`faq.${i + 1}.p`); p.textContent = t(`faq.${i + 1}.r`);
    d.open = !!abertos[i];
    d.append(s, p);
    return d;
  }));
}

function desenharAviso() {
  const box = $("#avisoTopo"), tem = !!conf.atualizacao && !shaders;
  box.classList.toggle("on", tem);
  const b = $("#avisoBtn");
  b.hidden = !tem || conf.jogo_aberto; // nunca interrompe o jogo: com ele aberto, espera
  if (!tem) return;
  $("#avisoTxt").textContent = t("atualizacao", { versao: conf.atualizacao }) + (conf.jogo_aberto ? ` (${t("atualizacao.espera_jogo")})` : "");
  b.textContent = t("acao.reiniciar");
  b.onclick = async () => {
    b.disabled = true;
    $("#splash").classList.remove("some");
    passoAbertura({ fase: "procurando" });
    try { await chamar("atualizar_launcher"); } catch (_) {}
    $("#splash").classList.add("some"); // no sucesso o processo já fechou e reabriu
    b.disabled = false;
  };
}

function passoAbertura(p) {
  const txt = $("#splashTxt"), barra = $("#splashBarra");
  const pct = p.total ? Math.floor((p.baixado * 100) / p.total) : 0;
  const k = { procurando: "abertura.procurando", baixando: "abertura.baixando", atualizando: "abertura.atualizando" }[p.fase];
  if (k) txt.textContent = t(k, { versao: p.versao || "", pct });
  txt.classList.toggle("on", !!k);
  barra.classList.toggle("on", !!k);
  barra.classList.toggle("indef", !!k && p.fase !== "baixando"); // sem fase não anima: escondida, ela ainda acordaria a tela
  barra.firstElementChild.style.transform = p.fase === "baixando" ? `scaleX(${pct / 100})` : "";
}

// ---------------------------------------------------------------- shaders
let tShaders = null, avisoAoJogar = "";
function comecarShaders(tipo) {
  if (shaders) return;
  if (tipo !== "aquecer") jogoPrimeira = true;
  shaders = { tipo, aviso: avisoAoJogar, passo: null, inicio: performance.now(), total: 0, pct: 0, custo: false, amostras: [] };
  clearInterval(tShaders);
  tShaders = setInterval(() => {
    // primeira vez de todas: se a build não contar nada no log, não fica aqui para sempre
    if (shaders && shaders.tipo !== "aquecer" && !shaders.passo && performance.now() - shaders.inicio > 300000) return terminarShaders();
    if (conf) desenhar();
  }, 1000);
}
// O motivo conferido na hora de jogar: o driver pode ter mudado com o launcher aberto. O evento "aquecendo"
// costuma chegar antes dele, com a tela de preparo já montada.
function motivoAgora(m) {
  avisoAoJogar = m;
  if (shaders && !(shaders.aviso === "cache" && !MOTIVOS[m])) shaders.aviso = m;
}
function passoShaders(p) {
  if (!shaders) return;
  if (p.fase === "cache_frio") { // a build viu que o driver perdeu o cache (patch 405): é aviso, não é etapa
    if (!MOTIVOS[shaders.aviso]) shaders.aviso = "cache";
    jogoPrimeira = true;
    if (conf) desenhar();
    return;
  }
  if (p.fase === "montando" && p.pct != null) {
    // a build diz quanto já foi pelo custo real (patch 404): vale mais que a contagem
    shaders.custo = true;
    shaders.pct = Math.max(shaders.pct, Math.min(99, p.pct));
    const agora = performance.now(), a = shaders.amostras;
    if (!a.length || a[a.length - 1].pct !== shaders.pct) a.push({ em: agora, pct: shaders.pct });
    while (a.length > 2 && agora - a[1].em > 180000) a.shift(); // ritmo dos últimos 3 minutos
  } else if (shaders.custo && (p.fase === "montando" || p.fase === "fila")) return;
  else if (p.fase === "montando") {
    // enquanto a lista é lida o total ainda cresce (6, depois 73.461, depois 83.712): "6 de 6" não é 100%.
    // A contagem só vale depois que o larp diz o tamanho da fila, ou se o total se repetir.
    if (!shaders.fila && p.total !== shaders.total) { shaders.total = p.total; return; }
    shaders.fila = true;
    // nunca anda para trás, e 100% só quando o larp diz que acabou
    shaders.pct = Math.max(shaders.pct, Math.min(99, Math.floor((p.feito * 100) / p.total)));
  } else if (p.fase === "fila") {
    shaders.fila = true;
    if (shaders.passo && shaders.passo.fase === "montando") return;
  }
  shaders.passo = p;
  if (shaders.tipo !== "aquecer" && p.fase === "montados") return terminarShaders();
  if (conf) desenhar();
}
// minutos que faltam, pelo ritmo recente; null enquanto não dá para dizer (o número é arredondado, sem contagem regressiva)
function faltaShaders() {
  const a = shaders.amostras, i = a[0], f = a[a.length - 1];
  if (!i || f.pct - i.pct < 3 || f.em - i.em < 45000) return null;
  return Math.max(1, Math.round((100 - f.pct) * (f.em - i.em) / (f.pct - i.pct) / 60000));
}
function terminarShaders() {
  clearInterval(tShaders);
  shaders = null;
  if (contaNaTela) avisoConta(true); // o preparo acabou: o aviso sai do texto da tela e vira recado
  if (conf) desenhar();
}

let procurandoBuild = false;
async function procurarBuild() {
  if (procurandoBuild || !conf || conf.jogo_aberto || progresso) return;
  procurandoBuild = true;
  try {
    if ((await api.invoke("procurar_build")) && !conf.jogo_aberto && !progresso) { comecarDownload(); await conferir(); }
  } catch (_) {} finally { procurandoBuild = false; }
}

// ---------------------------------------------------------------- painéis: detalhes e idiomas
let focoAntes = null, painel = null, tLog = null;
const painelAberto = () => !!painel;
function abrirPainel(el, foco) {
  if (painel) return;
  focoAntes = document.activeElement;
  painel = el;
  el.inert = false;
  $("#janela").inert = true;
  el.classList.add("on");
  document.body.classList.add("painel-aberto");
  foco.focus({ preventScroll: true });
}
function fecharPainel() {
  if (!painel) return;
  painel.classList.remove("on");
  painel.inert = true;
  painel.dispatchEvent(new Event("fechou"));
  painel = null;
  clearInterval(tLog);
  $("#janela").inert = false;
  document.body.classList.remove("painel-aberto");
  if (focoAntes && focoAntes.isConnected && focoAntes.offsetParent !== null && !focoAntes.closest("[inert]")) focoAntes.focus({ preventScroll: true });
  else focarTela();
}
function abrirDetalhes(secao) {
  $("#detCorpo").scrollTop = 0;
  abrirPainel($("#detalhes"), secao ? $("#log") : $("#fecharDetalhes"));
  if (secao) $(secao).scrollIntoView({ block: "start" });
  $("#log").textContent = "";
  const ler = async () => { const l = $("#log"), fim = !l.textContent || l.scrollTop + l.clientHeight >= l.scrollHeight - 8; l.textContent = await api.invoke("log_texto"); if (fim) l.scrollTop = l.scrollHeight; };
  ler();
  clearInterval(tLog);
  tLog = setInterval(ler, 2000);
}
function abrirIdiomas() {
  const grade = $("#gradeIdiomas");
  const ordem = IDIOMAS.map((i) => i.codigo).filter((c) => ini.idiomas.includes(c));
  grade.replaceChildren(...ordem.map((l) => {
    const b = document.createElement("button");
    b.className = "f btn";
    b.lang = l;
    b.dir = RTL.has(l) ? "rtl" : "ltr";
    b.textContent = NOMES[l] || l;
    if (l === document.documentElement.lang) b.setAttribute("aria-current", "true");
    b.addEventListener("click", () => { usarIdioma(l); api.invoke("definir", { idioma: l, perfil: null }); fecharPainel(); });
    return b;
  }));
  abrirPainel($("#painelIdioma"), grade.querySelector('[aria-current="true"]') || grade.firstElementChild);
}

// ---------------------------------------------------------------- navegação (setas, D-pad, analógico)
function focaveis() {
  const raiz = painel || $("#janela");
  return [...raiz.querySelectorAll(".f")].filter((e) => !e.disabled && e.getClientRects().length && getComputedStyle(e).visibility !== "hidden");
}
function mover(dir) {
  const lista = focaveis(), atual = document.activeElement;
  if (Apresenta.naZona(atual)) { if (dir === "esq" || dir === "dir") $("#aprProx").focus({ preventScroll: true }); return; } // cima e baixo são do treino
  if (!lista.includes(atual)) { painel ? lista[0]?.focus() : focarTela(); return; }
  const horizontal = dir === "esq" || dir === "dir";
  // na tela de início, esquerda e direita trocam a qualidade, com o foco nela ou no Jogar
  if (horizontal && !painel && (atual.id === "qualidade" || atual.id === "jogar")) return trocarQualidade(dir);
  // navegação espacial: na horizontal só anda dentro da mesma faixa; na vertical, o vizinho mais próximo e alinhado
  const a = atual.getBoundingClientRect();
  let melhor = null, nota = Infinity;
  for (const e of lista) {
    if (e === atual) continue;
    const r = e.getBoundingClientRect();
    const frente = { cima: a.top - r.bottom, baixo: r.top - a.bottom, esq: a.left - r.right, dir: r.left - a.right }[dir];
    const centro = { cima: a.top - r.top, baixo: r.top - a.top, esq: a.left - r.left, dir: r.left - a.left }[dir];
    if (frente < -8 || centro <= 4) continue;
    const sobreposto = horizontal ? Math.min(a.bottom, r.bottom) - Math.max(a.top, r.top) : Math.min(a.right, r.right) - Math.max(a.left, r.left);
    if (horizontal && sobreposto <= 0) continue;
    const lado = sobreposto > 0 ? 0 : -sobreposto;
    const desvio = horizontal ? Math.abs(r.top + r.bottom - a.top - a.bottom) / 2 : Math.abs(r.left - a.left);
    const n = Math.max(frente, 0) + lado * 0.6 + desvio * 0.02;
    if (n < nota) { nota = n; melhor = e; }
  }
  const suave = reduzir.matches ? "auto" : "smooth";
  if (melhor) {
    melhor.focus({ preventScroll: true });
    if (painel) melhor.scrollIntoView({ block: "nearest", behavior: suave });
    bip("mover");
  } else if (painel && !horizontal) {
    painel.querySelector("#detCorpo")?.scrollBy({ top: (dir === "baixo" ? 0.5 : -0.5) * innerHeight, behavior: suave });
  }
}
function confirmar() {
  const e = document.activeElement;
  if (!e || !e.classList.contains("f")) return focarTela();
  if (Apresenta.naZona(e)) return; // área de treino: o aperto é só treino
  if (e.id === "qualidade") return $("#jogar").focus({ preventScroll: true }); // escolheu: volta para o Jogar
  e.classList.add("apertado");
  setTimeout(() => e.classList.remove("apertado"), 130);
  bip("ok");
  e.click();
}
function voltar() {
  bip("voltar");
  if (Apresenta.treinaVoltar()) return; // no passo de treino, voltar é parte do que se aprende; pular fecha
  painel ? fecharPainel() : focarTela();
}

// dispositivo de entrada → dicas do rodapé
let entrada = "mouse";
function usarEntrada(e) {
  if (e === entrada) return;
  entrada = e;
  document.body.dataset.entrada = e;
  desenharDicas();
  desenharDicaMenu();
  if (contaNaTela) { $("#estadoMsg").textContent = textoConta(); $("#contaPrep").textContent = textoConta(); } // o aviso da conta acompanha o aparelho em uso
}
const GLIFOS = {
  teclado: { lados: ["← →", false], ok: ["Enter", false], voltar: ["Esc", false] },
  xbox: { lados: ["← →", false], ok: ["A", true], voltar: ["B", true] },
  ps: { lados: ["← →", false], ok: ["✕", true], voltar: ["○", true] },
  nintendo: { lados: ["← →", false], ok: ["A", true], voltar: ["B", true] }, // no Switch o A fica à direita
};
// ---------------------------------------------------------------- menu de mods dentro do jogo
// Só existe quando a build instalada traz o menu (conf.menu_mods). Sem ele nada disto aparece.
function desenharDicaMenu() {
  const el = $("#dicaMenu");
  if (!el) return;
  const pad = entrada !== "mouse" && entrada !== "teclado", f = pad ? entrada : "xbox";
  const quer = !!(conf && conf.menu_mods) && telaAtual === "pronto";
  el.hidden = !quer;
  if (quer) el.textContent = pad ? t("apr.lembrete_ctl", { combo: Disp.combo(f) }) : t("apr.lembrete_tec", { tecla: "F4" });
}
let apresentou = false;
function desenharMenuMods() {
  const tem = !!(conf && conf.menu_mods);
  $("#menuBtn").hidden = !tem;
  desenharDicaMenu();
  // a primeira vez abre sozinha, uma vez só, quando o início está calmo; depois é só pelo botão do rodapé
  if (tem && !conf.menu_visto && !apresentou && telaAtual === "pronto" && !painelAberto() && !ini.autojogar) {
    apresentou = true;
    setTimeout(() => { if (!painelAberto() && telaAtual === "pronto") Apresenta.abrir(); }, 900);
  }
}

function desenharDicas() {
  const g = GLIFOS[entrada === "mouse" || entrada === "teclado" ? "teclado" : Disp.grupo(entrada)] || GLIFOS.teclado;
  document.querySelectorAll("#dicas .tecla").forEach((el) => {
    const [txt, redonda] = g[el.dataset.g];
    el.textContent = txt;
    el.classList.toggle("redonda", redonda);
  });
}

document.addEventListener("keyup", (ev) => Apresenta.tecla(ev, false));
document.addEventListener("keydown", (ev) => {
  if (!ev.altKey) Apresenta.tecla(ev, true);
  const mapa = { ArrowUp: "cima", ArrowDown: "baixo", ArrowLeft: "esq", ArrowRight: "dir" };
  const ativo = document.activeElement;
  if (ev.key in mapa || ["Tab", "Enter", "Escape", " "].includes(ev.key)) usarEntrada("teclado");
  if (ev.key in mapa) { ev.preventDefault(); mover(mapa[ev.key]); }
  else if (ev.key === "Escape") { ev.preventDefault(); voltar(); }
  else if ((ev.key === "Enter" || ev.key === " ") && ativo?.classList.contains("f")) { ev.preventDefault(); if (!ev.repeat) confirmar(); }
});
document.addEventListener("pointerdown", () => usarEntrada("mouse"), true);
// como num console, o que está sob o ponteiro é o que está em foco
document.addEventListener("pointermove", (e) => {
  if (!e.movementX && !e.movementY) return;
  usarEntrada("mouse");
  const f = e.target.closest && e.target.closest(".f");
  if (f && f !== document.activeElement && !f.disabled && f.id !== "log") f.focus({ preventScroll: true });
}, true);

// controle: lê a Gamepad API só enquanto houver controle conectado
const pad = { anterior: {}, repetir: {}, laco: null };
// "Wireless Controller" sozinho é o DualShock 4, mas o da Microsoft se chama "Xbox Wireless Controller"
// (a decisão mora em dispositivos.js, que a apresentação do menu também usa)
const tipoPad = (id) => Disp.familia(id);
function lerPads() {
  const agora = performance.now();
  const pads = [...(navigator.getGamepads ? navigator.getGamepads() : [])].filter(Boolean);
  if (!pads.length) { clearInterval(pad.laco); pad.laco = null; return; }
  // sem o foco da janela (jogo aberto por cima, por exemplo) o controle não mexe no launcher
  const ativo = document.hasFocus();
  for (const g of pads) {
    const b = (i) => !!(g.buttons[i] && g.buttons[i].pressed);
    const ax = g.axes[0] || 0, ay = g.axes[1] || 0, fam = Disp.familia(g.id);
    if (ativo && Apresenta.aberta) Apresenta.pad(g);
    const estado = {
      ok: b(Disp.confirma(fam)), voltar: b(Disp.volta(fam)),
      cima: b(12) || ay < -0.55, baixo: b(13) || ay > 0.55, esq: b(14) || ax < -0.55, dir: b(15) || ax > 0.55,
    };
    for (const [k, v] of Object.entries(estado)) {
      const chave = `${g.index}:${k}`;
      const antes = pad.anterior[chave];
      if (v && ativo) Cena.mexeu();
      if (!ativo) { pad.repetir[chave] = agora + 380; } // só acompanha, para não disparar ao voltar
      else if (v && !antes) {
        usarEntrada(tipoPad(g.id));
        if (k === "ok") confirmar(); else if (k === "voltar") voltar(); else mover(k);
        pad.repetir[chave] = agora + 380;
      } else if (v && antes && k !== "ok" && k !== "voltar" && agora >= pad.repetir[chave]) {
        mover(k);
        pad.repetir[chave] = agora + 130;
      }
      pad.anterior[chave] = v;
    }
  }
}
// 60 Hz por timer (não por quadro): não depende do desenho e não perde toques curtos
function ligarPads() { if (!pad.laco) pad.laco = setInterval(lerPads, 16); }
window.addEventListener("gamepadconnected", () => { ligarPads(); Apresenta.mudouAparelho(); });
window.addEventListener("gamepaddisconnected", () => Apresenta.mudouAparelho());

// ---------------------------------------------------------------- início
async function iniciar() {
  const t0 = performance.now();
  Cena.iniciar($("#cena"));
  document.querySelectorAll(".tela").forEach((s) => (s.inert = true));
  ini = await api.invoke("inicial");
  reserva = await lerIdioma("en");
  await lerIdiomas();
  await usarIdioma(ini.idioma);

  // abertura: a onda se desenha enquanto procura launcher novo (no máximo poucos segundos)
  api.listen("atualizacao_passo", (ev) => passoAbertura(ev.payload));
  const tTxt = setTimeout(() => passoAbertura({ fase: "procurando" }), 420);
  const ab = await api.invoke("abertura");
  clearTimeout(tTxt);
  if (ab === "atualizando") return; // o processo vai fechar e reabrir já atualizado

  $("#idiomaBtn").addEventListener("click", abrirIdiomas);
  $("#painelIdioma").addEventListener("click", (e) => { if (e.target.id === "painelIdioma") fecharPainel(); });
  $("#estado").addEventListener("click", () => abrirDetalhes());
  $("#estadoBtn").addEventListener("click", () => { recado(""); abrirDetalhes("#tRegistro"); });
  $("#novidadesBtn").addEventListener("click", () => abrirDetalhes());
  $("#menuBtn").addEventListener("click", () => Apresenta.abrir());
  $("#fecharDetalhes").addEventListener("click", fecharPainel);
  $("#veu").addEventListener("click", fecharPainel);
  $("#minimizar").addEventListener("click", () => janelaTauri && janelaTauri.minimize());
  $("#maximizar").addEventListener("click", () => janelaTauri && janelaTauri.toggleMaximize());
  $("#fechar").addEventListener("click", () => janelaTauri && janelaTauri.close());
  $("#somBtn").addEventListener("click", () => { somLigado = !somLigado; localStorage.setItem("vblank.som", somLigado ? "1" : "0"); desenharSom(); bip("ok"); });
  $("#fluxer").addEventListener("click", () => api.invoke("abrir_comunidade"));
  $("#mudarRaiz").addEventListener("click", async () => { try { await chamar("mudar_raiz"); } catch (_) {} conferir(); });
  document.querySelectorAll("[data-abrir]").forEach((b) => b.addEventListener("click", () => chamar("abrir", { qual: b.dataset.abrir }).catch(() => {})));
  $("#jogar").addEventListener("click", async () => {
    const b = $("#jogar");
    if (abrindoJogo) return; // trava interna, sem "disabled": desligar o botão derrubaria o foco
    abrindoJogo = true;
    recado(t("jogar.abrindo"));
    b.setAttribute("aria-busy", "true");
    try {
      jogoCaiu = false;
      avisoAoJogar = (conf.preparo || {})[perfil] || "";
      const p = perfil, j = await chamar("jogar_agora", { perfil });
      if (j && j.motivo != null) motivoAgora(j.motivo);
      jogoPrimeira = !!(shaders ? shaders.aviso : avisoAoJogar);
      jogoPerfil = p;
      if (jogoCaiu) return; // fechou antes de a resposta chegar: o recado do erro fica (o finally ajeita a tela)
      if (j && j.aquecimento === "aquecer") { recado(""); comecarShaders("aquecer"); avisoConta(true); }
      else if (j && j.aquecimento === "primeira_vez") { recado(""); comecarShaders("primeira"); avisoConta(true); }
      else avisoConta();
    } catch (_) {
    } finally {
      abrindoJogo = false;
      b.removeAttribute("aria-busy");
      await conferir();
    }
  });

  api.listen("progresso", (ev) => {
    const p = ev.payload, agora = performance.now();
    if (p.fase === "baixando" && vel.t) {
      const dt = (agora - vel.t) / 1000, db = p.baixado - vel.bytes;
      if (dt > 0.05 && db >= 0) vel.bps = vel.bps ? vel.bps * 0.8 + (db / dt) * 0.2 : db / dt; // média móvel: número estável
    } else vel.desde = agora;
    vel.t = agora; vel.bytes = p.baixado;
    progresso = p;
    if (conf) desenhar();
  });
  api.listen("build_fim", async () => { progresso = null; vel.t = 0; vel.bps = 0; await conferir(); });
  api.listen("aquecendo", (ev) => { if (ev.payload) comecarShaders("aquecer"); else terminarShaders(); });
  api.listen("shaders_passo", (ev) => passoShaders(ev.payload));
  const jogoFechou = async (codigoFim) => {
    jogoCaiu = true; jogoPerfil = null; tirarAvisoConta();
    terminarShaders();
    // -1073741819 não diz nada a ninguém; 0xC0000005 é o que se acha numa busca
    const c = codigoFim, codigo = c < 0 ? `0x${(c >>> 0).toString(16).toUpperCase()}` : c;
    if (c !== 0) recado(t("jogo.fechou_erro", { codigo }), true, true);
    await conferir();
    procurarBuild(); // build nova que chegou com o jogo aberto entra agora
  };
  api.listen("outra_placa", () => conferir());
  api.listen("jogo_fim", (ev) => jogoFechou(ev.payload));
  // com o jogo na tela o launcher é suspenso (sono.rs): solta o céu antes e confere tudo ao voltar
  api.listen("dormir", () => { contaNaTela = false; $("#contaPrep").hidden = true; $("#estadoLinha").classList.remove("conta"); Cena.soltar(); });
  api.listen("acordar", async (ev) => {
    Cena.retomar();
    if (shaders && shaders.tipo !== "aquecer" && !ev.payload) terminarShaders(); // acabaram enquanto dormia
    await conferir();
    viverCena();
  });
  api.listen("atualizacao", () => conferir());
  api.listen("procurar_build", () => procurarBuild());
  window.addEventListener("focus", () => { viverCena(); conferir(); });
  window.addEventListener("blur", viverCena);
  document.addEventListener("visibilitychange", viverCena);
  reduzir.addEventListener("change", viverCena);

  await conferir();
  const resta = Math.max(0, (reduzir.matches ? 0 : 760) - (performance.now() - t0));
  setTimeout(() => { passoAbertura({ fase: "" }); $("#splash").classList.add("some"); }, resta);
  if (ini.fim) jogoFechou(ini.fim); // a página caiu com o jogo aberto, e ele fechou com erro
  if (ab === "sem_rede") recado(t("abertura.sem_rede"));
  if (ab === "falhou") recado(t("abertura.falhou"), true);
  // a internet voltou: continua o download sozinho, de onde parou
  window.addEventListener("online", () => { if (conf && !progresso && item("build").texto === "chk.build.sem_conexao") { comecarDownload(); desenhar(); } });
  procurarBuild();
  setInterval(() => { if (conf && !progresso && !shaders && !conf.jogo_aberto && !document.hidden) conferir(true); }, 6000);
  if (navigator.getGamepads && [...navigator.getGamepads()].some(Boolean)) ligarPads();
}

function falhaJs(msg) {
  try { recado(t("erro.generico"), true); } catch (_) {}
  try { api.invoke("log_js", { msg: String(msg).slice(0, 500) }); } catch (_) {}
}
window.addEventListener("error", (e) => falhaJs(`${e.message} @${e.filename}:${e.lineno}`));
window.addEventListener("unhandledrejection", (e) => falhaJs(e.reason && (e.reason.message || JSON.stringify(e.reason))));
iniciar().catch((e) => falhaJs(e && (e.message || JSON.stringify(e))));
