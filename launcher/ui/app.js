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
const LIBERADOS = ["fiel", "leve", "personalizado"]; // Fiel e Leve: perfis::DISPONIVEIS no núcleo; Personalizado: personalizado.rs
const ORDEM = ["pasta", "dump", "completo", "build", "gpu", "upscaler", "disco", "memoria", "controle"];
const SEM_ALARDE = ["upscaler", "controle"]; // informam, mas não viram "com avisos" na tela de início

let dic = {}, reserva = {};
let placaAvisada = false, placaGravada = false, guardadoVisto = false;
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
  document.querySelectorAll("[data-t-ph]").forEach((el) => el.setAttribute("placeholder", t(el.dataset.tPh)));
  document.querySelectorAll("[data-t-aria]").forEach((el) => el.setAttribute("aria-label", t(el.dataset.tAria)));
  $("#idiomaNome").textContent = NOMES[l] || l;
  desenharFaq();
  desenharAjuda();
  desenharSom();
  desenharDicas();
  desenharDicaMenu();
  Controles.desenhar();
  Suporte.desenhar();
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
function desenharOtim() {
  const b = $("#otimBtn"), on = !!(conf && conf.otimizacoes_extras);
  b.textContent = t(on ? "otim.ligado" : "otim.desligado");
  b.setAttribute("aria-checked", String(on));
}
function desenharModMenu() {
  desenharOtim();
  const b = $("#modMenuBtn"), tem = !!(conf && conf.menu_mods);
  b.hidden = !tem;
  if (!tem) return;
  const on = conf.mod_menu_ligado !== false;
  b.textContent = t(on ? "modmenu.ligado" : "modmenu.desligado");
  b.setAttribute("aria-checked", String(on));
}
function desenharSom() {
  const b = $("#somBtn");
  b.textContent = t(somLigado ? "som.ligado" : "som.desligado");
  b.setAttribute("aria-checked", String(somLigado));
}

// ---------------------------------------------------------------- comandos e recados
async function chamar(cmd, args) {
  try {
    const r = await api.invoke(cmd, args);
    if ($("#estadoLinha").classList.contains("erro") && $("#estadoBtn").hidden) recado("");
    return r;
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
  if (txt && !comRegistro && fixo !== "sempre") tRecado = setTimeout(() => el.classList.remove("on"), fixo ? 60000 : erro ? 60000 : 6000); // o erro diz o que fazer: fica até a próxima ação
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
  $("#prontoTxt").textContent = pr === "primeira" ? `${t("primeira.tit")}\n${t("primeira.tempo")}` : pr === "continua" ? `${t("continua.tit")}\n${t("continua.txt")}` : MOTIVOS[pr] ? `${t(MOTIVOS[pr])}\n${t("refazer.tempo")}` : ""; // aqui só o resumo: a explicação inteira aparece durante a espera
  const outra = conf.outra_placa ? t("placa.outra", { nome: conf.outra_placa }) : "";
  desenharMaquina(outra);
  desenharDetectado();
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
  Controles.espera(tela === "andamento" && !!(shaders || progresso));
  desenharCena(passo);
  desenharPe(passo);
  desenharDetalhes();
  desenharAviso();
  desenharMenuMods();
  viverCena();
  if (mudou && !painelAberto() && !Abertura.ativa) focarTela();
  if (ini.autojogar && tela === "pronto" && !jaAutojogou && !Abertura.ativa) { jaAutojogou = true; setTimeout(() => $("#jogar").click(), 400); }
}

function focarTela() {
  const s = document.querySelector(".tela.on");
  const alvo = s && s.querySelector(".f:not(:disabled)");
  (alvo || $("#estado")).focus({ preventScroll: true });
}

function desenharPasso(p) {
  $("#passoTit").textContent = t(p.tit);
  const diz = t(p.txt || p.item.texto, { raiz: conf.raiz, dump: conf.dump, ...p.item.dados });
  $("#passoTxt").textContent = p.id === "pasta" && !diz.includes(conf.raiz) ? `${diz}\n\u2066${conf.raiz}\u2069` : diz; // onde a pasta vai nascer
  const box = $("#passoAcoes"), chave = `${p.id}|${document.documentElement.lang}`;
  if (box.dataset.chave === chave) return; // não recria: o foco não se perde
  const tinhaFoco = box.contains(document.activeElement);
  box.dataset.chave = chave;
  box.replaceChildren(...p.acoes.map(([k, fn], i) => botao(i ? "secundaria" : "principal", t(k), fn)));
  if (tinhaFoco) box.firstElementChild.focus();
}

// "Detectamos: <placa> · <processador>. Já deixamos o melhor para o seu PC." + selos de "ainda não testado" + aviso de placa trocada
const nomeCpu = (d) => (d.processador || "").replace(/^\d+(st|nd|rd|th) Gen /, ""); // "13th Gen Intel Core i7" → "Intel Core i7"
function textoDetectado() {
  const d = conf && conf.detectado;
  if (!d) return "";
  if (!d.placa) return t("det.linha_sem_placa");
  return d.processador ? t("det.linha", { placa: d.placa, cpu: nomeCpu(d) }) : t("det.linha_sem_cpu", { placa: d.placa });
}
// uma linha só com a placa e o processador; o resto (não testado, outra placa no PC, teclas do jogo) mora em Detalhes
function desenharMaquina(outra) {
  const d = conf.detectado, el = $("#maquina");
  const nomes = d && d.placa ? [d.placa, nomeCpu(d)].filter(Boolean).join(" · ") : "";
  el.textContent = outra || (d && !d.placa ? t("det.linha_sem_placa") : nomes || (conf.gpu ? conf.gpu.nome : ""));
  el.classList.toggle("aviso", !!outra);
}
function mostrarRecado(el, on) {
  if (!on && el.contains(document.activeElement)) focarTela(); // o botão some: o foco não pode ficar nele
  el.classList.toggle("on", on);
  el.inert = !on;
}
function desenharDetectado() {
  const d = conf && conf.detectado;
  const nt = d ? (d.selo_placa && d.selo_cpu ? t("det.selo.ambos") : d.selo_placa ? t("det.selo.placa") : d.selo_cpu ? t("det.selo.cpu") : "") : "";
  const selos = d ? [nt, d.outras > 0 && t("det.outras")].filter(Boolean) : [];
  $("#infoSelos").textContent = selos.join(" "); $("#infoSelos").hidden = !selos.length;
  const troca = !!(d && d.trocou && !placaAvisada);
  mostrarRecado($("#detAviso"), troca);
  if (troca) $("#detAvisoTxt").textContent = t(d.escolhas_voltaram ? "det.trocou_voltou" : "det.trocou");
  else if (d && !d.trocou && !placaGravada) { placaGravada = true; api.invoke("placa_vista"); } // primeira vez: guarda a placa de agora
  if ($("#persDetectado")) $("#persDetectado").textContent = textoDetectado();
  mostrarRecado($("#guardadoAviso"), !!(conf && conf.guardado) && !guardadoVisto && !troca); // um aviso por vez
}
function desenharQualidade() {
  const box = $("#qualidade");
  if (!box.querySelector(".opcao")) {
    LIBERADOS.forEach((id) => {
      const o = document.createElement("span");
      o.className = "opcao";
      o.setAttribute("role", "radio");
      o.dataset.id = id;
      o.append(document.createElement("span"), document.createElement("small"));
      o.addEventListener("click", () => escolher(id));
      box.append(o);
    });
  }
  box.querySelectorAll(".opcao").forEach((o) => {
    o.setAttribute("aria-checked", String(o.dataset.id === perfil));
    o.firstElementChild.textContent = t(`qual.${o.dataset.id}.nome`);
    o.lastElementChild.textContent = conf && conf.recomendado === o.dataset.id ? t("qual.recomendado") : "";
  });
  const desc = $("#qualDesc"), frase = t(`qual.${perfil}.desc`);
  if (desc.textContent !== frase) {
    desc.textContent = frase;
    if (telaAtual === "pronto") desc.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160, easing: "cubic-bezier(0.23, 1, 0.32, 1)" });
  }
  $("#persBtn").hidden = perfil !== "personalizado";
  porMarcador();
}
// um traço só, que desliza até a qualidade escolhida (anda com transform; mede a palavra, que muda com o idioma)
function porMarcador() {
  const o = $('#qualidade .opcao[aria-checked="true"]'), m = $("#marcador");
  if (!o || !o.offsetWidth) return;
  m.style.transform = `translate(${o.offsetLeft}px, ${o.offsetTop + o.offsetHeight}px) scaleX(${o.offsetWidth / 100})`;
  if (!m.classList.contains("on")) requestAnimationFrame(() => requestAnimationFrame(() => m.classList.add("on"))); // a primeira posição não desliza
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
    txt = shaders.aviso === "continua" ? junta("continua.txt", "primeira.mundo") : MOTIVOS[shaders.aviso] ? junta(MOTIVOS[shaders.aviso], "refazer.tempo", "primeira.mundo") : shaders.tipo === "aquecer" ? junta("shaders.aquecer") : junta("primeira.duas", "primeira.janela");
    if (conf.outra_placa) txt = `${t("placa.outra", { nome: conf.outra_placa })}\n${txt}`; // quem espera o preparo precisa saber já
    if (p.fase === "montando" && shaders.custo) {
      if (shaders.pct > 0) pct = shaders.pct; // nos primeiros segundos a lista ainda está chegando
      else a = t("shaders.abrindo");
      c = restaShaders(p.resta);
    } else if (p.fase === "montando") {
      pct = shaders.pct;
      a = t("shaders.contagem", { feito: num(p.feito), total: num(p.total) });
    } else {
      if (p.fase === "fila") a = t("shaders.montando", { total: num(p.total) });
      else if (p.fase === "montados" || p.fase === "gravados") { a = t("shaders.gravando"); pct = p.fase === "gravados" ? 100 : 99; } // o fim de verdade é "preload done"
      else if (shaders.tipo === "aquecer") a = t("shaders.abrindo");
    }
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
    } else if (p.fase === "feito") {
      tit = t("instalando.titulo"); pct = 100; a = t("chk.build.pronto");
    } else {
      tit = t(p.fase === "conferindo" && !progresso ? "estado.conferindo" : "instalando.titulo");
      a = p.fase === "conferindo" && progresso ? t("chk.build.conferindo") : "";
    }
  }
  if (shaders) Ajudante.sair();
  else if (progresso && telaAtual === "andamento" && !Abertura.ativa) { Ajudante.entrar(); Ajudante.progresso(pct ?? (progresso.fase === "baixando" ? 0 : 99)); }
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
  if (document.body.classList.contains("abrindo") && !Abertura.nascendo) return Cena.mostrar(0.06, null);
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
  else if (passo && progresso) { e = "anda"; s = progresso.fase === "baixando" ? t("estado.baixando", { pct: progresso.pct || 0 }) : t("instalando.titulo"); }
  est.dataset.e = e;
  txt.textContent = s;
  const b = item("build");
  const nov = conf.build_nova, tem = !!(nov && nov.notas);
  $("#versao").textContent = telaAtual === "pronto" && b.dados.versao && !tem ? t("build.versao", b.dados) : ""; // "O que mudou na X" já diz a versão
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
    if (it.id === "build" && progresso && estado !== "ok") { const f = progresso.fase === "feito" ? "pronto" : progresso.fase; estado = f === "pronto" ? "ok" : "pendente"; texto = `chk.build.${f}`; d.pct = progresso.pct; }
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
// Os PCs em que nós testamos e o que cada um mostrou: ui/testados.json, o mesmo arquivo que o site usa.
let testados = null;
async function desenharTestados() {
  if (!testados) testados = await (await fetch("testados.json")).json();
  $("#testados").replaceChildren(...testados.map((pc) => {
    const li = document.createElement("li"), b = document.createElement("b"), p = document.createElement("p");
    b.textContent = pc.placa; p.textContent = `${pc.processador} · ${num(pc.ram)} GB RAM`;
    li.append(b, p);
    if (pc.fps) {
      const dl = document.createElement("dl");
      for (const [nome, valor] of [["FPS", num(pc.fps)], ["RAM", `${num(pc.ram_usada, 1)} GB`], ["VRAM", `${num(pc.vram_usada, 1)} GB`]]) {
        const d = document.createElement("div"), dt = document.createElement("dt"), dd = document.createElement("dd");
        const v = document.createElement("bdi"); v.dir = "ltr"; v.textContent = valor; // "10,5 GB" não vira "GB 10,5" em árabe
        dt.textContent = nome; dd.append(v); d.append(dt, dd); dl.append(d);
      }
      li.append(dl);
    }
    return li;
  }));
  $("#testadosNota").textContent = t("sobre.nota", { leve: t("qual.leve.nome") });
  $("#testadosNota").hidden = !testados.some((pc) => pc.fps);
}
function desenharFaq() {
  desenharTestados();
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
    b.disabled = true; b.setAttribute("aria-busy", "true");
    try { await chamar("atualizar_launcher"); } catch (_) {} // no sucesso o processo fecha e reabre; quem mostra é o robô
    await fecharCortina();
    b.disabled = false; b.removeAttribute("aria-busy");
  };
}

// atualização pedida com o launcher já aberto: a cortina da abertura volta, com o robô
let cortina = null;
function passoLauncher(p) {
  if (!["baixando", "atualizando"].includes(p.fase)) return;
  if (!Abertura.ativa && !cortina) { cortina = Abertura.cortina(); $("#janela").inert = true; }
  Abertura.passo(p);
}
async function fecharCortina() {
  if (!cortina) return;
  await Abertura.falhar();
  cortina.remove(); cortina = null;
  $("#janela").inert = false; focarTela();
}

// ---------------------------------------------------------------- shaders
let tShaders = null, avisoAoJogar = "";
function comecarShaders(tipo) {
  if (shaders) return;
  if (tipo !== "aquecer") jogoPrimeira = true;
  shaders = { tipo, aviso: avisoAoJogar, passo: null, inicio: performance.now(), total: 0, pct: 0, custo: false };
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
// O tempo que falta, com o número e o arredondamento do quadro de dentro do jogo (pipeline/make/eta.rs, Label::of):
// de 5 em 5 segundos até um minuto e meio, depois minutos, depois horas. Os dois têm de dizer a mesma coisa.
function restaShaders(s) {
  if (s == null) return "";
  if (s <= 8) return t("shaders.quase");
  const u = (n, unit) => n.toLocaleString(document.documentElement.lang, { style: "unit", unit, unitDisplay: "short" });
  let tempo;
  if (s < 95) tempo = u(Math.max(10, Math.round(s / 5) * 5), "second");
  else if (s < 5400) tempo = u(Math.max(2, Math.round(s / 60)), "minute");
  else { const m = Math.round(s / 300) * 5; tempo = `${u(Math.floor(m / 60), "hour")} ${u(m % 60, "minute")}`; }
  return t("tempo.restante", { tempo: `~${tempo}` });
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
  desenharMenuMods();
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

// ---------------------------------------------------------------- relatórios (só com o aceite da pessoa)
let ajuda = { disponivel: false, resposta: null, ultimo: null, partida: null };
async function lerAjuda() {
  try { ajuda = await api.invoke("ajuda"); } catch (_) {}
  desenharAjuda();
}
function desenharAjuda() {
  const on = ajuda.resposta === true, b = $("#ajudaBtn");
  $("#ajudaBox").hidden = !ajuda.disponivel;
  b.textContent = t(on ? "ajuda.ligado" : "ajuda.desligado");
  b.setAttribute("aria-checked", String(on));
  $("#ajudaVer").hidden = !ajuda.ultimo;
  $("#ajudaUltimo").textContent = ajuda.ultimo || "";
  Suporte.desenhar();
  if (!ajuda.ultimo) { $("#ajudaUltimo").hidden = true; $("#ajudaVer").setAttribute("aria-expanded", "false"); }
}
async function responderAjuda(sim) {
  await chamar("ajudar", { sim });
  await lerAjuda();
}
// aparece a cada abertura até a pessoa aceitar ou pedir para não ver mais; nunca por cima de outra coisa
async function convidar() {
  await lerAjuda();
  if (ajuda.disponivel && ajuda.resposta === null && !painel && telaAtual === "pronto" && !Apresenta.aberta) abrirPainel($("#convite"), $("#ajudaSim"));
}
function ligarAjuda() {
  $("#ajudaSim").addEventListener("click", () => { fecharPainel(); responderAjuda(true); });
  $("#ajudaDepois").addEventListener("click", () => fecharPainel());
  $("#ajudaNunca").addEventListener("click", () => { fecharPainel(); responderAjuda(false); });
  $("#ajudaBtn").addEventListener("click", () => { bip("ok"); responderAjuda(ajuda.resposta !== true); });
  $("#ajudaVer").addEventListener("click", () => { const l = $("#ajudaUltimo"); l.hidden = !l.hidden; $("#ajudaVer").setAttribute("aria-expanded", String(!l.hidden)); if (!l.hidden) l.scrollIntoView({ block: "nearest" }); });
  $("#ajudaApagar").addEventListener("click", async () => {
    const b = $("#ajudaApagar"); b.disabled = true;
    try { await chamar("ajuda_apagar"); await lerAjuda(); b.textContent = t("ajuda.apagado"); clearTimeout(b.volta); b.volta = setTimeout(() => { b.textContent = t("ajuda.apagar"); }, 2500); } catch (_) {} finally { b.disabled = false; }
  });
}

// ---------------------------------------------------------------- Personalizado
// O núcleo (personalizado.rs) decide tudo: o que está disponível, o motivo de cada opção apagada, os selos e os avisos.
// Aqui só se desenha e se manda a escolha de volta; nada de regra duplicada.
let pers = null, persMais = false;
const PERS_FRENTE = ["upscaler", "qualidade", "fg", "gerador", "fps", "rt"];
const PERS_MAIS = ["console", "resolucao", "reflex", "antilag2", "mfg"];
const PADRAO_PERS = { console: "series-s", resolucao: "auto", upscaler: "auto", qualidade: "auto", fps: "auto", fg: "off", gerador: "auto", rt: true, reflex: "auto", antilag2: "auto", mfg: false };
// nomes que não se traduzem (marcas e medidas); o resto vem do dicionário
const NOME_FIXO = { dlss: "DLSS", fsr4: "FSR 4", fsr3: "FSR 3", fsr: "FSR", mvfg: "MVFG", "series-s": "Series S", "series-x": "Series X", "4k": "4K", "720p": "720p", "936p": "936p", "1080p": "1080p", "1440p": "1440p", "3440x1440": "3440x1440", "5120x1440": "5120x1440" };
function nomeOpcao(linha, id) {
  if (NOME_FIXO[id] && !(linha === "gerador" && id === "auto")) return NOME_FIXO[id];
  if (/^\d+x?$/.test(id)) return id;
  return t(`pers.op.${id}`);
}
function campoPers(linha, id) { // o valor da escolha, no formato que o núcleo guarda
  return linha === "rt" || linha === "mfg" ? id === "on" : id;
}
async function mandarPers(escolhas) {
  pers = await api.invoke("personalizado_salvar", { escolhas });
  desenharPers();
}
function escolherPers(linha, id) {
  mandarPers({ ...pers.escolhas, [linha]: campoPers(linha, id) });
}
function linhaPers(l) {
  const el = document.createElement("div");
  el.className = "pers-linha";
  el.dataset.linha = l.id;
  const nome = document.createElement("p"), desc = document.createElement("p"), grupo = document.createElement("div"), motivo = document.createElement("p");
  nome.className = "pers-nome"; nome.textContent = t(`pers.${l.id}.nome`);
  desc.className = "pers-desc"; desc.textContent = t(`pers.${l.id}.desc`);
  grupo.className = "pers-opcoes"; grupo.setAttribute("role", "radiogroup"); grupo.setAttribute("aria-label", nome.textContent);
  motivo.className = "pers-motivo"; motivo.setAttribute("aria-live", "polite");
  const primeiroApagado = l.opcoes.find((o) => !o.ok), autoRec = l.opcoes.some((o) => o.id === "auto" && o.recomendado); // com o Automático recomendado, um selo só
  const resumo = () => { motivo.textContent = primeiroApagado ? `${nomeOpcao(l.id, primeiroApagado.id)}: ${t(primeiroApagado.motivo)}` : ""; };
  resumo();
  for (const o of l.opcoes) {
    const b = document.createElement("button");
    b.className = "f btn pers-op";
    b.setAttribute("role", "radio");
    b.dataset.id = o.id;
    b.setAttribute("aria-checked", String(o.id === l.escolhido));
    if (!o.ok) b.setAttribute("aria-disabled", "true");
    const txt = document.createElement("span");
    txt.textContent = nomeOpcao(l.id, o.id);
    b.append(txt);
    if (o.recomendado && (o.id === "auto" || !autoRec)) { const r = document.createElement("i"); r.className = "pers-tag"; r.textContent = t("pers.recomendado"); b.append(r); }
    if (l.usa && o.id === l.usa && o.id !== "auto") { // o que o Automático usa neste PC: etiqueta sempre, e contorno quando ele é o escolhido
      const a = document.createElement("i"); a.className = "pers-tag auto"; a.textContent = t("pers.op.auto"); b.append(a);
      b.classList.toggle("em-uso", l.escolhido === "auto");
    }
    if (o.selo) { const s = document.createElement("i"); s.className = "pers-tag teste"; s.textContent = t("pers.selo.teste"); b.append(s); }
    const dizer = () => { motivo.textContent = o.ok ? (primeiroApagado ? `${nomeOpcao(l.id, primeiroApagado.id)}: ${t(primeiroApagado.motivo)}` : "") : `${nomeOpcao(l.id, o.id)}: ${t(o.motivo)}`; };
    b.addEventListener("focus", dizer);
    b.addEventListener("mouseenter", dizer);
    b.addEventListener("click", () => { if (o.ok) escolherPers(l.id, o.id); else dizer(); });
    grupo.append(b);
  }
  el.append(nome, desc, grupo, motivo);
  return el;
}
function desenharPers() {
  if (!pers) return;
  $("#persDetectado").textContent = textoDetectado();
  const foco = document.activeElement, guarda = foco && foco.closest && foco.closest("#painelPers") ? [foco.closest(".pers-linha")?.dataset.linha, foco.dataset.id, foco.id] : null;
  const por = Object.fromEntries(pers.linhas.map((l) => [l.id, l]));
  // "começar de": Fiel ou Leve
  const partir = document.createElement("div");
  const pn = document.createElement("p"), pd = document.createElement("p"), pg = document.createElement("div");
  pn.className = "pers-nome"; pn.textContent = t("pers.partir.nome");
  pd.className = "pers-desc"; pd.textContent = t("pers.partir.desc");
  pg.className = "pers-opcoes"; pg.setAttribute("role", "radiogroup"); pg.setAttribute("aria-label", pn.textContent);
  for (const id of ["fiel", "leve"]) {
    const b = document.createElement("button");
    b.className = "f btn pers-op"; b.setAttribute("role", "radio"); b.dataset.id = id; b.dataset.partir = "1";
    b.setAttribute("aria-checked", String(pers.escolhas.partir_de === id));
    b.textContent = t(`qual.${id}.nome`);
    b.addEventListener("click", () => mandarPers({ ...pers.escolhas, partir_de: id }));
    pg.append(b);
  }
  partir.append(pn, pd, pg);
  $("#persPartir").replaceChildren(...partir.childNodes);
  $("#persFrente").replaceChildren(...PERS_FRENTE.filter((id) => por[id] && por[id].visivel).map((id) => linhaPers(por[id])));
  $("#persMaisLinhas").replaceChildren(...PERS_MAIS.filter((id) => por[id] && por[id].visivel).map((id) => linhaPers(por[id])));
  $("#persMaisLinhas").hidden = !persMais;
  const mais = $("#persMais");
  mais.textContent = t(persMais ? "pers.menos" : "pers.mais");
  mais.setAttribute("aria-expanded", String(persMais));
  $("#persAv").textContent = t(avAberto ? "pers.av.fechar" : "pers.av.abrir");
  $("#persAv").setAttribute("aria-expanded", String(avAberto));
  $("#persAvBox").hidden = !avAberto;
  $("#persAvDesc").textContent = t("pers.av.desc");
  const avisos = pers.avisos.map((k) => { const p = document.createElement("p"); p.className = "pers-aviso"; p.textContent = t(k); return p; });
  if (pers.pouco_testada) { const p = document.createElement("p"); p.className = "pers-aviso"; p.textContent = t("pers.pouco_testada"); avisos.push(p); }
  $("#persAvisos").replaceChildren(...avisos);
  if (guarda) { // o foco volta para o mesmo botão (a tela foi redesenhada)
    const [linha, id, idEl] = guarda;
    const alvo = idEl ? document.getElementById(idEl) : (linha ? document.querySelector(`#painelPers [data-linha="${linha}"] [data-id="${id}"]`) : document.querySelector(`#painelPers [data-partir][data-id="${id}"]`));
    (alvo || $("#persMais")).focus({ preventScroll: true });
  }
}
// ---------------------------------------------------------------- opções avançadas: as linhas do F10 do jogo
// A lista (grupos, nomes, valores e textos de ajuda do próprio larp) é gerada do código dele por tools/gerar-f10-avancadas.mjs.
let avDados = null, av = null, avAberto = false, avBusca = "";
const avGrupos = new Set();
function txtLarp(o) { // texto do larp no idioma de agora; sem tradução do larp, inglês
  if (!o) return "";
  const l = document.documentElement.lang || "en", base = l.split("-")[0];
  const chinês = base === "zh" ? (/-(TW|HK|MO|Hant)/.test(l) ? "zh-TW" : "zh-CN") : null;
  return o[l] || (chinês && o[chinês]) || o[base] || o.en || "";
}
const chaveAv = (l) => (l.arquivo === "menu_style.ini" ? "menu:" : "") + l.chave;
const igualAv = (a, b) => String(a).trim().toLowerCase() === String(b).trim().toLowerCase() || (a !== "" && b !== "" && !isNaN(a) && !isNaN(b) && Number(a) === Number(b));
function semRt(l) { return av && av.sem_rt && (l.chave.startsWith("rt_") || l.chave === "bvh_quality"); }
function indiceAv(l) {
  const v = av.atual[chaveAv(l)] ?? "default";
  const i = l.valores.findIndex((x) => igualAv(x.id, v));
  return i < 0 ? 0 : i;
}
async function definirAv(l, id) {
  av = await api.invoke("personalizado_definir", { chave: chaveAv(l), valor: id });
  desenharAv(true);
}
function linhaAv(l) {
  const el = document.createElement("div");
  el.className = "av-linha"; el.dataset.chave = chaveAv(l);
  const i = indiceAv(l), rec = av.recomendado[chaveAv(l)] ?? "default";
  const mudou = av.mudados.includes(chaveAv(l)), apagada = semRt(l);
  const nome = document.createElement("p"), ajuda = document.createElement("p"), ctl = document.createElement("div"), motivo = document.createElement("p");
  nome.className = "pers-nome"; nome.textContent = txtLarp(l.rotulo) || l.chave;
  if (mudou) { const m = document.createElement("i"); m.className = "pers-tag"; m.textContent = t("pers.av.mudou"); nome.append(" ", m); }
  if (l.nao_testada) { const m = document.createElement("i"); m.className = "pers-tag teste"; m.textContent = t("pers.av.nao_testada"); nome.append(" ", m); }
  ajuda.className = "pers-desc"; ajuda.textContent = txtLarp(l.ajuda);
  ctl.className = "av-ctl"; ctl.setAttribute("role", "group"); ctl.setAttribute("aria-label", nome.firstChild.textContent);
  const passo = (d) => { const n = (i + d + l.valores.length) % l.valores.length; definirAv(l, String(l.valores[n].id)); };
  const ante = document.createElement("button"), prox = document.createElement("button"), val = document.createElement("span"), volta = document.createElement("button");
  ante.className = prox.className = "f btn av-passo"; ante.textContent = document.documentElement.dir === "rtl" ? "›" : "‹"; prox.textContent = document.documentElement.dir === "rtl" ? "‹" : "›";
  ante.setAttribute("aria-label", t("pers.av.anterior")); prox.setAttribute("aria-label", t("pers.av.proximo"));
  val.className = "av-valor"; val.setAttribute("aria-live", "polite");
  const atual = l.valores[i];
  // "padrão" não diz o valor: onde o launcher conhece o que vai valer, mostra o valor; senão, "Padrão do jogo"
  const real = atual.id === "default" ? l.valores.find((x) => x.id !== "default" && igualAv(x.id, rec)) : null;
  val.textContent = real ? (txtLarp(real.rotulo) || real.id) : atual.id === "default" ? t("pers.av.padrao_jogo") : (txtLarp(atual.rotulo) || atual.id);
  if (igualAv(atual.id, rec)) { const r = document.createElement("i"); r.className = "pers-tag"; r.textContent = t("pers.recomendado"); val.append(" ", r); }
  volta.className = "f btn"; volta.textContent = t("pers.av.voltar_linha"); volta.hidden = !mudou;
  if (apagada) { for (const b of [ante, prox]) b.setAttribute("aria-disabled", "true"); motivo.textContent = t("pers.motivo.sem_rt"); }
  else { ante.addEventListener("click", () => passo(-1)); prox.addEventListener("click", () => passo(1)); }
  volta.addEventListener("click", () => definirAv(l, null));
  motivo.className = "pers-motivo";
  ctl.append(ante, val, prox, volta);
  el.append(nome, ajuda, ctl, motivo);
  return el;
}
function desenharAv(manter) {
  if (!avDados || !av) return;
  const q = avBusca.trim().toLowerCase(), foco = manter && document.activeElement && document.activeElement.closest && document.activeElement.closest(".av-linha")?.dataset.chave;
  const quais = (g) => g.secoes.flatMap((s) => s.linhas.map((l) => [s, l])).filter(([, l]) => !q || `${txtLarp(l.rotulo)} ${l.chave} ${txtLarp(l.ajuda)}`.toLowerCase().includes(q));
  const lista = document.createDocumentFragment();
  let total = 0;
  for (const g of avDados.grupos) {
    const linhas = quais(g);
    if (!linhas.length) continue;
    total += linhas.length;
    const aberto = q ? true : avGrupos.has(g.id);
    const cab = document.createElement("button");
    cab.className = "f btn av-grupo"; cab.setAttribute("aria-expanded", String(aberto)); cab.dataset.grupo = g.id;
    cab.textContent = `${txtLarp(g.nome) || g.id} (${linhas.length})`;
    cab.addEventListener("click", () => { if (avGrupos.has(g.id)) avGrupos.delete(g.id); else avGrupos.add(g.id); desenharAv(); });
    lista.append(cab);
    if (!aberto) continue;
    let ultima = null;
    for (const [s, l] of linhas) {
      if (s.id !== ultima && g.secoes.length > 1) { const h = document.createElement("p"); h.className = "av-secao"; h.textContent = txtLarp(s.nome) || s.id; lista.append(h); }
      ultima = s.id;
      lista.append(linhaAv(l));
    }
  }
  $("#persAvLista").replaceChildren(lista);
  $("#persAvContagem").textContent = total ? t("pers.av.contagem", { n: total }) : t("pers.av.nenhuma");
  if (foco) document.querySelector(`#persAvLista [data-chave="${CSS.escape(foco)}"] .av-passo`)?.focus({ preventScroll: true });
}
async function abrirAvancadas() {
  if (!avDados) avDados = await (await fetch("f10-avancadas.json")).json();
  av = await api.invoke("personalizado_avancadas");
  desenharPers();
  desenharAv();
}
async function abrirPers() {
  pers = await api.invoke("personalizado_painel", { escolhas: null });
  persMais = false; avAberto = false;
  desenharPers();
  const p = $("#painelPers");
  p.addEventListener("fechou", () => conferir(), { once: true }); // o preparo de shaders pode ter mudado
  abrirPainel(p, $("#fecharPers"));
}

// ---------------------------------------------------------------- navegação (setas, D-pad, analógico)
function focaveis() {
  const raiz = painel || $("#janela");
  return [...raiz.querySelectorAll(".f")].filter((e) => !e.disabled && e.getClientRects().length && getComputedStyle(e).visibility !== "hidden");
}
function mover(dir) {
  const lista = focaveis(), atual = document.activeElement;
  if (Apresenta.naZona(atual)) { const frente = document.documentElement.dir === "rtl" ? "esq" : "dir"; if (dir === frente) $("#aprProx").click(); else if (dir === "esq" || dir === "dir") $("#aprVoltar").click(); return; } // a tela diz "para seguir, aperte →"; cima e baixo são do treino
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
    painel.querySelector(".det-corpo")?.scrollBy({ top: (dir === "baixo" ? 0.5 : -0.5) * innerHeight, behavior: suave });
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
  Controles.desenhar();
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
  const quer = !!(conf && conf.menu_mods);
  el.hidden = !quer;
  if (quer) el.textContent = pad ? t("apr.lembrete_ctl", { combo: Disp.combo(f) }) : t("apr.lembrete_tec", { tecla: "F4" });
}
let apresentou = false, tApresenta = null;
function desenharMenuMods() {
  const tem = !!(conf && conf.menu_mods);
  desenharModMenu();
  Controles.desenhar();
  desenharDicaMenu();
  // a primeira vez abre sozinha, uma vez só, quando o início está calmo; depois é só pelo botão do rodapé
  if (tem && !conf.menu_visto && !apresentou && !Abertura.ativa && telaAtual === "pronto" && !painelAberto() && !ini.autojogar) {
    clearTimeout(tApresenta); // com outra janela na frente, espera ela fechar
    tApresenta = setTimeout(() => { if (!apresentou && !painelAberto() && telaAtual === "pronto") { apresentou = true; Apresenta.abrir(); } }, 900);
  }
}

function desenharDicas() {
  const g = GLIFOS[entrada === "mouse" || entrada === "teclado" ? "teclado" : Disp.grupo(entrada)] || GLIFOS.teclado;
  document.querySelectorAll(".tecla[data-g]").forEach((el) => {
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
  // escrevendo: as teclas são do texto. Cima e baixo saem do campo quando ele acaba, como o Tab
  if (ativo?.matches("input, textarea")) {
    const ini = ativo.selectionStart === 0 && ativo.selectionEnd === 0, fim = ativo.selectionStart === ativo.value.length;
    if (!(ev.key === "Escape" || (ev.key === "ArrowUp" && ini) || (ev.key === "ArrowDown" && fim))) return;
  }
  if (ev.key in mapa) { ev.preventDefault(); mover(mapa[ev.key]); }
  else if (ev.key === "Escape") { ev.preventDefault(); voltar(); }
  else if ((ev.key === "Enter" || ev.key === " ") && ativo?.classList.contains("f")) { ev.preventDefault(); if (!ev.repeat) confirmar(); }
});
document.addEventListener("pointerdown", () => usarEntrada("mouse"), true);
// como num console, o que está sob o ponteiro é o que está em foco
document.addEventListener("pointermove", (e) => {
  if (!e.movementX && !e.movementY) return;
  usarEntrada("mouse");
  if (document.activeElement?.matches("input, textarea")) return; // escrevendo: só o clique tira o foco do texto
  const f = e.target.closest && e.target.closest(".f");
  if (f && f !== document.activeElement && !f.disabled && f.id !== "log" && f.id !== "fechar") f.focus({ preventScroll: true });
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
  Cena.iniciar($("#cena"));
  document.querySelectorAll(".tela").forEach((s) => (s.inert = true));
  ini = await api.invoke("inicial");
  reserva = await lerIdioma("en");
  await lerIdiomas();
  await usarIdioma(ini.idioma);

  // abertura: o logo se monta enquanto procura launcher novo (no máximo poucos segundos). Achou: o robô entra e atualiza.
  viverCena();
  api.listen("atualizacao_passo", (ev) => passoLauncher(ev.payload));
  const procura = api.invoke("abertura");
  let achou = false;
  procura.then(() => (achou = true), () => (achou = true));
  await Abertura.logo();
  if (!achou && !Abertura.oficinaAberta) Abertura.dizer(t("abertura.procurando"));
  const ab = await procura;
  if (ab === "atualizando") return; // o processo vai fechar e reabrir já atualizado
  if (ab === "falhou") await Abertura.falhar();
  const antes = localStorage.getItem("vblank.versao");
  localStorage.setItem("vblank.versao", ini.versao);
  if (antes ? antes !== ini.versao : !!ini.perfil) { Abertura.dizer(""); await Abertura.visita(ini.versao); } // sem registro e com qualidade já escolhida: veio de uma versão anterior a esta tela

  $("#idiomaBtn").addEventListener("click", abrirIdiomas);
  $("#painelIdioma").addEventListener("click", (e) => { if (e.target.id === "painelIdioma") fecharPainel(); });
  $("#estado").addEventListener("click", () => abrirDetalhes());
  $("#estadoBtn").addEventListener("click", () => { recado(""); abrirDetalhes("#tRegistro"); });
  $("#novidadesBtn").addEventListener("click", () => abrirDetalhes());
  $("#menuBtn").addEventListener("click", () => abrirPainel($("#painelCtl"), $("#fecharCtl")));
  $("#fecharCtl").addEventListener("click", fecharPainel);
  $("#ctlTreinar").addEventListener("click", () => { fecharPainel(); Apresenta.abrir(); });
  $("#fecharDetalhes").addEventListener("click", fecharPainel);
  $("#fecharIdioma").addEventListener("click", fecharPainel);
  new ResizeObserver(porMarcador).observe($("#qualidade"));
  $("#persBtn").addEventListener("click", abrirPers);
  $("#guardadoOk").addEventListener("click", () => { guardadoVisto = true; api.invoke("guardado_visto"); desenharDetectado(); });
  $("#detOk").addEventListener("click", () => { placaAvisada = true; api.invoke("placa_vista"); desenharDetectado(); });
  $("#fecharPers").addEventListener("click", fecharPainel);
  $("#persPronto").addEventListener("click", fecharPainel);
  $("#persMais").addEventListener("click", () => { persMais = !persMais; desenharPers(); });
  $("#persReset").addEventListener("click", async () => { pers = await api.invoke("personalizado_voltar", { chave: null }); av = await api.invoke("personalizado_avancadas"); desenharPers(); desenharAv(); }); // as rápidas e as avançadas
  $("#persAv").addEventListener("click", () => { avAberto = !avAberto; if (avAberto) abrirAvancadas(); else desenharPers(); });
  $("#persBusca").addEventListener("input", (e) => { avBusca = e.target.value; desenharAv(); });
  $("#persAvTudo").addEventListener("click", async () => { pers = await api.invoke("personalizado_voltar", { chave: null }); av = await api.invoke("personalizado_avancadas"); desenharPers(); desenharAv(); });
  $("#veu").addEventListener("click", fecharPainel);
  $("#minimizar").addEventListener("click", () => janelaTauri && janelaTauri.minimize());
  $("#maximizar").addEventListener("click", () => janelaTauri && janelaTauri.toggleMaximize());
  $("#fechar").addEventListener("click", () => janelaTauri && janelaTauri.close());
  $("#otimBtn").addEventListener("click", async () => { const on = !conf.otimizacoes_extras; conf.otimizacoes_extras = on; await chamar("otimizacoes_extras_ligar", { ligado: on }); desenharOtim(); bip("ok"); });
  $("#modMenuBtn").addEventListener("click", async () => { const on = !(conf.mod_menu_ligado !== false); conf.mod_menu_ligado = on; await chamar("mod_menu_ligar", { ligado: on }); desenharModMenu(); bip("ok"); });
  ligarAjuda();
  Suporte.ligar();
  $("#copiarLog").addEventListener("click", async () => {
    const b = $("#copiarLog"), texto = await api.invoke("log_texto");
    try { await navigator.clipboard.writeText(texto); } catch (_) { // sem permissão de área de transferência: copia pela seleção
      const s = getSelection(); s.selectAllChildren($("#log")); document.execCommand("copy"); s.removeAllRanges();
    }
    b.textContent = t("registro.copiado"); bip("ok");
    clearTimeout(b.volta); b.volta = setTimeout(() => { b.textContent = t("registro.copiar"); }, 2000);
  });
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
  api.listen("build_fim", async () => {
    vel.t = 0; vel.bps = 0;
    const certo = Ajudante.aqui && telaAtual === "andamento" && (await api.invoke("conferir")).checklist.itens.some((i) => i.id === "build" && i.estado === "ok");
    if (certo) { progresso = { fase: "feito" }; desenhar(); await Ajudante.concluir(); }
    else Ajudante.sair();
    progresso = null;
    await conferir();
  });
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
  api.listen("dormir", () => { tirarAvisoConta(); Cena.soltar(); }); // com o jogo na tela o aviso já foi lido: deixado aqui, voltaria quando o jogo fecha
  api.listen("acordar", async (ev) => {
    lerAjuda();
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
  await Abertura.viajar(() => desenharCena(proximoPasso()));
  focarTela();
  if (ini.autojogar) desenhar();
  desenharMenuMods();
  if (ini.fim) jogoFechou(ini.fim); // a página caiu com o jogo aberto, e ele fechou com erro
  if (ab === "sem_rede") recado(t("abertura.sem_rede"));
  if (ab === "falhou") recado(t("abertura.falhou"), true);
  convidar().then(Suporte.ler);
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
