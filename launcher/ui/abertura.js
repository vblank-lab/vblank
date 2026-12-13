// Abertura do launcher, atualização com o robô e a visita dele depois de atualizar.
// Linha do tempo da abertura (ms): 0 o bloco laranja respira; 240 a linha do horizonte corre; 460, 840 e 1220 três batidas:
// em cada uma um pedaço do sinal se desenha e a noite clareia; 1120 o nome sobe letra por letra; 2100 (ou quando a procura por
// versão nova termina) o nome viaja até o lugar dele na tela, o sinal vai para a barra do alto e o sol nasce.
// Qualquer tecla, botão ou clique pula. Só transform, opacity e o traço do sinal se movem.
"use strict";
const Abertura = (() => {
  const $ = (s) => document.querySelector(s);
  const SAI = "cubic-bezier(0.23, 1, 0.32, 1)", VAI = "cubic-bezier(0.77, 0, 0.175, 1)";
  const calmo = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const dorme = (ms) => new Promise((r) => setTimeout(r, ms));
  let nascendo = false, ativa = true, pulou = false, animacoes = [], avisarPulo = null;
  const pulo = new Promise((r) => (avisarPulo = r));
  const espera = (ms) => Promise.race([dorme(ms), pulo]);

  function mover(el, quadros, duration, delay = 0, easing = SAI) {
    const a = el.animate(quadros, { duration: calmo ? 1 : duration, delay: calmo ? 0 : delay, easing, fill: "both" });
    animacoes.push(a);
    if (pulou) a.finish();
    return a;
  }
  function pular() { if (!ativa || pulou) return; pulou = true; animacoes.forEach((a) => { try { a.finish(); } catch (_) {} }); avisarPulo(); }
  const tecla = (e) => { if (!ativa) return; e.preventDefault(); e.stopImmediatePropagation(); if (!oficina) pular(); };
  addEventListener("keydown", tecla, true);
  addEventListener("pointerdown", (e) => { if (ativa && !oficina && !e.target.closest(".controles-janela")) pular(); }, true);

  // ---------------------------------------------------------------- o logo se monta
  async function logo() {
    const letras = $("#abNome");
    letras.replaceChildren(..."vblank.lab".split("").map((c) => { const s = document.createElement("span"); s.textContent = c; return s; }));
    // o reflexo na água é uma cópia do logo, de cabeça para baixo, que faz os mesmos movimentos
    const eu = $("#abLogo"), agua = eu.cloneNode(true);
    agua.removeAttribute("id"); agua.querySelectorAll("[id]").forEach((e) => e.removeAttribute("id"));
    agua.setAttribute("aria-hidden", "true"); agua.classList.add("ab-agua"); eu.before(agua);
    const dois = (sel, n = 0) => [eu, agua].map((x) => x.querySelectorAll(sel)[n]);
    const todos = (els, ...r) => els.forEach((e) => mover(e, ...r));
    const noite = $("#abNoite"), bloco = dois(".abertura-bloco"), l1 = dois(".abertura-onda"), l2 = dois(".abertura-onda", 1), risco = $("#abHz i");
    todos(bloco, [{ opacity: 0, transform: "scale(.6)" }, { opacity: 1, transform: "scale(1.12)", offset: .6 }, { opacity: 1, transform: "none" }], 460);
    mover($("#abHz"), [{ opacity: 0, transform: "scaleX(.02)" }, { opacity: 1, transform: "none" }], 820, 240, VAI);
    todos(dois(".ab-halo"), [{ opacity: 0 }, { opacity: .3 }], 460);
    const batida = (ms, de, ate, forca, luz) => {
      setTimeout(() => { if (ativa && !nascendo && !oficina) Cena.mostrar(luz, null); }, calmo ? 0 : ms);
      mover(noite, [{ opacity: de }, { opacity: ate }], 420, ms);
      todos(bloco, [{ transform: "none" }, { transform: `scale(${forca})`, offset: .3 }, { transform: "none" }], 380, ms);
    };
    todos(l1, [{ strokeDashoffset: 260 }, { strokeDashoffset: 0 }], 520, 460, VAI); batida(460, 1, .74, 1.35, .16);
    todos(l2, [{ strokeDashoffset: 60 }, { strokeDashoffset: 0 }], 300, 840, SAI); batida(840, .74, .5, 1.35, .27);
    batida(1220, .5, .24, 1.55, .4);
    mover(risco, [{ transform: "translateX(-100%)" }, { transform: "translateX(400%)" }], 1300, 700, VAI);
    [0, 34, 62, 92, 118, 146, 176, 198, 226, 250].forEach((d, i) => todos(dois(".ab-nome span", i), [{ opacity: 0, transform: "translateY(55%)" }, { opacity: 1, transform: "none" }], 460, 1120 + d));
    await espera(calmo ? 500 : 2100);
  }

  // ---------------------------------------------------------------- o logo viaja e a tela nasce
  async function viajar(nascer) {
    const nome = $("#abNome"), onda = $("#abOnda"), casa = $(".tela.on .nome"), barra = $(".barra .onda-logo");
    const voo = (el, alvo, ms, atraso) => {
      const a = el.getBoundingClientRect(), b = alvo.getBoundingClientRect(), k = b.width / a.width;
      const x = b.left + b.width / 2 - a.left - a.width / 2, y = b.top + b.height / 2 - a.top - a.height / 2, hoje = new DOMMatrix(getComputedStyle(el).transform);
      return mover(el, [{ transform: hoje.toString() }, { transform: `translate(${x + hoje.e}px, ${y + hoje.f}px) scale(${hoje.a * k})` }], ms, atraso, VAI);
    };
    dizer("");
    const tinhaOficina = !!$("#splash.trabalho");
    mover($("#abHz"), [{ opacity: 0 }], 260);
    if ($(".ab-agua")) mover($(".ab-agua"), [{ opacity: 0 }], 320);
    mover($("#abNoite"), [{ opacity: 0 }], 900, 0, VAI);
    nascendo = true; nascer();
    if (tinhaOficina || calmo || pulou || !document.hasFocus()) {
      mover($("#abLogo"), [{ opacity: 0 }], 220);
      await dorme(calmo ? 10 : 200);
    } else {
      voo(onda, barra, 760, 0);
      const ultimo = casa ? voo(nome, casa, 820, 30) : mover(nome, [{ opacity: 0, transform: `${getComputedStyle(nome).transform === "none" ? "" : getComputedStyle(nome).transform} translateY(-1rem)` }], 260);
      mover($("#abLogo .ab-halo"), [{ opacity: 0 }], 300);
      await Promise.race([dorme(560), pulo]);
      document.body.classList.add("chegando"); // o resto da tela já entra enquanto o nome termina de pousar
      await Promise.race([ultimo.finished.catch(() => {}), pulo]);
    }
    ativa = false;
    document.body.classList.remove("abrindo", "chegando");
    $("#splash").remove();
    removeEventListener("keydown", tecla, true);
  }

  const dizer = (txt) => { const e = $("#splashTxt"); if (txt) e.textContent = txt; e.classList.toggle("on", !!txt); };

  // ---------------------------------------------------------------- a oficina: o robô atualiza o launcher
  let oficina = null;
  function abrirOficina(versao) {
    if (oficina) return oficina;
    const o = (oficina = { versao, real: 0, visto: 0, ligada: true });
    const caixa = $("#splash");
    caixa.classList.remove("some"); caixa.hidden = false;
    o.robo = Mascote.criar($("#oficina"));
    document.querySelectorAll(".ab-logo").forEach((e) => mover(e, [{ opacity: 0 }], 260));
    mover($("#abNoite"), [{ opacity: .5 }], 500);
    Cena.mostrar(.3, null);
    mover($("#abHz"), [{ opacity: 0 }], 260);
    caixa.classList.add("trabalho");
    o.entrada = (async () => {
      await dorme(200);
      await o.robo.chegar(t("mascote.oi"));
      o.robo.trabalhar();
      o.desde = performance.now();
    })();
    // a barra nunca pula: anda no ritmo do conserto e nunca passa do que já chegou de verdade
    const passo = 80;
    o.relogio = setInterval(() => {
      if (o.desde) o.visto = Math.min(o.real, o.visto + passo * .027);
      const n = Math.floor(o.visto);
      o.robo.progresso(n);
      dizer(o.visto >= 100 ? t("abertura.atualizando") : t("abertura.baixando", { versao: o.versao || "", pct: n }));
      $("#splashBarra").classList.add("on");
      $("#splashBarra span").style.transform = `scaleX(${o.visto / 100})`;
    }, passo);
    return o;
  }
  async function concluirOficina() {
    const o = oficina;
    if (!o || o.fim) return;
    o.fim = true; o.real = 100;
    await o.entrada;
    while (o.visto < 100) await dorme(60);
    await dorme(500);
    await o.robo.comemorar();
    clearInterval(o.relogio); $("#splashBarra").classList.remove("on"); // o texto fica: entre o tchau e a reabertura, ele diz o que falta
    await o.robo.tchau(t("mascote.tchau"));
    await o.robo.sair();
  }
  async function falharOficina() {
    const o = oficina;
    if (!o) return;
    o.fim = true; clearInterval(o.relogio);
    await o.entrada;
    dizer(""); $("#splashBarra").classList.remove("on");
    await o.robo.lamentar(); await o.robo.sair();
    oficina = null;
  }

  // o primeiro abrir depois de atualizar: ele mostra a máquina pronta, cumprimenta e vai embora (qualquer tecla pula)
  async function visita(versao) {
    if (pulou) return;
    $("#splash").classList.add("trabalho");
    document.querySelectorAll(".ab-logo").forEach((e) => mover(e, [{ opacity: 0 }], 260));
    mover($("#abNoite"), [{ opacity: .4 }], 400);
    mover($("#abHz"), [{ opacity: 0 }], 260);
    const r = Mascote.criar($("#oficina"));
    r.pronta();
    await espera(150);
    await Promise.race([(async () => { await r.chegar(t("mascote.novo", { versao })); await r.tchau(""); })(), pulo]);
    await r.sair();
  }

  return {
    logo, viajar, dizer, visita, pular,
    get ativa() { return ativa; }, get nascendo() { return nascendo; },
    // a cortina de novo, com o launcher já aberto (a da abertura saiu da página)
    cortina() {
      const d = document.createElement("div");
      d.className = "abertura"; d.id = "splash";
      d.innerHTML = '<div class="ab-noite" id="abNoite"></div><div class="ab-hz" id="abHz"></div><div class="ab-logo" id="abLogo"></div><div class="ab-oficina" id="oficina"></div><div class="ab-pe"><p class="abertura-txt" id="splashTxt" role="status" aria-live="polite"></p><div class="abertura-barra" id="splashBarra" aria-hidden="true"><span></span></div></div>';
      document.body.append(d);
      mover(d, [{ opacity: 0 }, { opacity: 1 }], 280);
      return d;
    },
 get oficinaAberta() { return !!oficina; },
    // passos que vêm do núcleo: baixando (com bytes) e atualizando (já trocou o arquivo; espera o tchau para reabrir)
    passo(p) {
      if (p.fase === "baixando") { const o = abrirOficina(p.versao); if (p.total) o.real = Math.max(o.real, Math.min(99, (p.baixado * 100) / p.total)); }
      else if (p.fase === "atualizando") { abrirOficina(p.versao); concluirOficina().then(() => api.invoke("pode_reabrir")); }
    },
    falhar: falharOficina,
  };
})();

// ---------------------------------------------------------------- o mesmo robô na tela de baixar e instalar o vblank.lab
const Ajudante = (() => {
  let r = null, entrada = null, fim = null;
  const dorme = (ms) => new Promise((ok) => setTimeout(ok, ms));
  return {
    get aqui() { return !!r; },
    entrar() {
      if (r) return;
      const meu = (r = Mascote.criar(document.querySelector("#ajudante")));
      entrada = (async () => { await dorme(250); await meu.chegar(t("mascote.oi")); if (!fim) meu.trabalhar(); await dorme(3600); })();
    },
    progresso(v) { if (r) r.progresso(v); },
    // deu certo: termina o conserto, comemora, dá tchau e só então a tela muda
    async concluir() {
      if (!r) return;
      const meu = r;
      await entrada;
      fim = true; meu.progresso(100); await dorme(500);
      await meu.comemorar(); await meu.tchau(t("mascote.tchau")); await meu.sair();
      r = null; fim = null;
    },
    sair() { if (!r) return; const meu = r; r = null; fim = null; meu.sair(); },
  };
})();
