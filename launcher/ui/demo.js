// Modo demonstração: só existe quando a página roda FORA do launcher (sem window.__TAURI__),
// por exemplo para tirar prints ou para quem traduz ver o texto no lugar.
//   index.html?demo=pronto|falta_dump|incompleto|gpu|sem_rede|baixando|instalando|shaders|shaders_etapa|primeira|jogando&lang=de&gpu=nvidia
//   demo=sem_permissao e demo=build_<codigo> (disco_cheio, antivirus, relogio, build_corrompida...): o que dá errado
//   &tela=atualizando|novidades|detalhes|idiomas|aviso|erro|jogo_erro|parado: painéis e recados por cima
//   &tela=pior: os dados mais compridos que aparecem de verdade (pasta, placa, arquivos que faltam, novidades)
"use strict";
(function () {
  if (window.__TAURI__) return;
  const q = new URLSearchParams(location.search);
  const demo = q.get("demo") || "pronto";
  const tela = q.get("tela");
  const lang = q.get("lang") || "pt-BR";
  const nvidia = q.get("gpu") === "nvidia";
  const pior = tela === "pior";
  const raiz = pior ? "D:\\Arquivos da família Wiśniewska-Kowalczyk\\Jogos e emuladores\\Instalados em dezembro de 2026\\vblank.lab" : "C:\\vblank.lab";
  const gpu = pior
    ? { nome: "NVIDIA GeForce RTX 3080 Ti Laptop GPU with Max-Q Design (Microsoft Basic Render Driver)", vram_mb: 16384, driver: "32.0.15.6614", fsr4: false }
    : nvidia
    ? { nome: "NVIDIA GeForce RTX 4060 Laptop GPU", vram_mb: 8188, driver: "32.0.15.6614", fsr4: false }
    : { nome: "AMD Radeon RX 6600M", vram_mb: 8176, driver: "32.0.21025.1024", fsr4: true };
  gpu.outras = tela === "duas_placas" || q.get("duas") === "1" ? 1 : 0;
  const it = (id, estado, texto, dados) => ({ id, estado, texto, dados: dados || {} });
  const ok = (id, texto, dados) => it(id, "ok", texto, dados);
  const base = {
    pasta: ok("pasta", "chk.pasta.ok"),
    dump: ok("dump", "chk.dump.ok"),
    completo: ok("completo", "chk.completo.ok"),
    build: ok("build", "chk.build.ok", { versao: "0.2.0" }),
    gpu: ok("gpu", "chk.gpu.ok", { nome: gpu.nome, vram: String(Math.round(gpu.vram_mb / 1024)), driver: gpu.driver }),
    upscaler: gpu.fsr4 ? ok("upscaler", "chk.upscaler.fsr4") : it("upscaler", "aviso", "chk.upscaler.fsr3"),
    disco: pior ? it("disco", "aviso", "chk.disco.pouco_driver", { livre: "3", precisa: "20", disco: "C:" }) : ok("disco", "chk.disco.ok", { livre: "412" }),
    ...(tela === "memoria" || tela === "memoria_off" || pior ? { memoria: it("memoria", "aviso", tela === "memoria" ? "chk.memoria.pouca" : "chk.memoria.desligada", { livre: "29", precisa: "31" }) } : {}),
    controle: q.get("controle") === "ps" ? ok("controle", "chk.controle.playstation") : ok("controle", "chk.controle.xbox"),
  };
  const falta = { build: it("build", "pendente", "chk.build.baixando", { pct: "42" }) };
  const estados = {
    pasta: { pasta: it("pasta", "pendente", "chk.pasta.falta") },
    falta_dump: { dump: it("dump", "erro", "chk.dump.falta"), completo: it("completo", "pendente", "chk.completo.espera") },
    incompleto: { completo: it("completo", "erro", "chk.completo.falta", { n: "3", lista: pior ? "game_scarlett_master.exe, common.rpf, levels.rpf, data\\, audio.rpf, audio_rel.rpf, scaleform_generic.rpf, textures_streaming_high.rpf" : "levels.rpf, data\\, audio.rpf" }) },
    gpu: { gpu: it("gpu", "erro", "chk.gpu.sem_d3d12", { nome: gpu.nome }) },
    sem_rede: { build: it("build", "erro", "chk.build.sem_conexao") },
    baixando: falta, instalando: falta,
    sem_permissao: { pasta: it("pasta", "erro", "chk.pasta.sem_permissao") },
  };
  if (demo.startsWith("build_")) {
    const codigo = demo.slice(6), download = ["sha256", "extrair"].includes(codigo);
    estados[demo] = { build: it("build", "erro", download ? "erro.download_ruim" : `erro.${codigo}`, { codigo }) };
  }
  const itens = Object.values({ ...base, ...(estados[demo] || {}) });
  const pode = itens.every((i) => ["ok", "aviso", "info"].includes(i.estado));
  const handlers = {};
  const notas = pior ? Array(6).fill("Cenas com muita chuva à noite na ponte ficam sem travadas em placas com 6 GB, e o controle DualSense volta a vibrar depois de desconectar.").join("\n") : lang === "pt-BR" ? "Controles genéricos, Switch Pro e 8BitDo funcionam.\nMenos travadas ao dirigir rápido." : "Generic, Switch Pro and 8BitDo controllers work.\nFewer hitches when driving fast.";
  const respostas = {
    inicial: { versao: "0.3.1", idioma: lang, idiomas: [], perfil: q.get("perfil") || (String(tela).startsWith("pers") ? "personalizado" : null), raiz: "C:\\vblank.lab", autojogar: false },
    conferir: {
      checklist: { itens, pode_jogar: pode },
      outra_placa: tela === "outra_placa" || pior ? (pior ? "AMD Radeon(TM) RX Vega 11 Processor Graphics" : "AMD Radeon(TM) 780M") : null,
      recomendado: q.get("gpu") === "forte" ? "fiel" : "leve",
      gpu,
      raiz,
      dump: demo === "falta_dump" || pior ? `${raiz}\\dump` : "D:\\Jogos\\Xbox",
      dump_externo: demo !== "falta_dump",
      livre_gb: 412,
      jogo_aberto: ["shaders", "shaders_etapa", "shaders_continua", "shaders_custo", "shaders_driver", "shaders_cache", "primeira", "jogando"].includes(demo),
      atualizacao: tela === "aviso" ? "0.2.1" : null,
      preparo: Object.fromEntries(["fiel", "leve", "personalizado"].map((p) => [p, tela === "primeira" || demo === "primeira" ? "primeira" : tela === "continua" || demo === "shaders_continua" ? "continua" : ["driver", "placa"].includes(tela) ? tela : ""])),
      detectado: {
        placa: gpu.nome, processador: q.get("cpu") === "amd" ? "AMD Ryzen 7 5800X" : q.get("cpu") === "xeon" ? "Intel Xeon E5-2680 v4" : "13th Gen Intel Core i7-13620H",
        classe: nvidia ? "rtx_20_30" : "amd_fsr4", upscaler: nvidia ? "dlss" : "fsr4", selo_placa: nvidia || q.get("gpu") === "intel", selo_cpu: q.get("cpu") === "amd",
        outras: gpu.outras, trocou: q.get("trocou") === "1" || q.get("trocou") === "2", escolhas_voltaram: q.get("trocou") === "2",
      },
      guardado: q.get("guardado") === "1",
      mod_menu_ligado: true,
      otimizacoes_extras: true,
      menu_mods: q.get("menu") === "1" || q.get("menu") === "novo",
      menu_visto: q.get("menu") !== "novo",
      build_nova: tela === "novidades" || pior || demo === "baixando" ? { versao: "0.2.0", notas } : null,
    },
    log_texto: "[demo] vblank.lab 0.2.0 aberto\n[demo] build 0.2.0 instalada e conferida",
  };

  // telas que dependem de evento, e painéis
  const MB = 1048576;
  const emitir = (ev, payload, em) => setTimeout(() => handlers[ev] && handlers[ev]({ payload }), em);
  window.addEventListener("load", () => {
    const b = (baixado) => ({ fase: "baixando", pct: Math.floor(baixado / 5), baixado: baixado * MB, total: 500 * MB });
    if (demo === "baixando") for (let i = 0; i <= (tela === "parado" ? 4 : 12); i++) emitir("progresso", b(174 + i * 3), 300 + i * 270);
    if (demo === "instalando") emitir("progresso", { fase: "extraindo", pct: 0, baixado: 0, total: 0 }, 300);
    if (demo.startsWith("shaders")) emitir("aquecendo", true, 250);
    if (demo === "shaders") [[6, 6], [11929, 73461]].forEach(([feito, total], i) => emitir("shaders_passo", { fase: "montando", feito, total }, 260 + i * 20));
    if (demo === "shaders") emitir("shaders_passo", { fase: "fila", total: 83211 }, 320);
    if (demo === "shaders") for (let i = 0; i <= 14; i++) emitir("shaders_passo", { fase: "montando", feito: 40120 + i * 900, total: 83712 }, 350 + i * 300);
    if (demo === "shaders_etapa") emitir("shaders_passo", { fase: "fila", total: 83510 }, 400);
    // a abertura inteira só com &abre=1; nos testes ela é pulada para a tela aparecer logo
    if (tela === "atualizando") {
      for (let i = 0; i <= 10; i++) emitir("atualizacao_passo", { fase: "baixando", versao: "0.3.2", baixado: i * 0.5 * MB, total: 5 * MB }, 700 + i * 250);
      if (q.get("abre")) emitir("atualizacao_passo", { fase: "atualizando", versao: "0.3.2" }, 3600);
    } else if (!q.get("abre")) Abertura.pular();
    if (tela === "detalhes") setTimeout(abrirDetalhes, 1300);
    if (q.get("rolar")) setTimeout(() => document.querySelector(q.get("rolar"))?.scrollIntoView({ block: "center" }), 2000);
    if (tela === "controles") setTimeout(() => document.querySelector("#menuBtn").click(), 1300);
    if (tela === "suporte") setTimeout(() => document.querySelector("#supBtn").click(), 1300);
    if (tela === "idiomas") setTimeout(abrirIdiomas, 1300);
    if (String(tela).startsWith("pers")) setTimeout(async () => { await abrirPers(); if (tela === "pers_mais") { persMais = true; desenharPers(); } if (tela === "pers_av") { avGrupos.add("look.tab.display"); avGrupos.add("look.tab.quality"); avAberto = true; await abrirAvancadas(); document.querySelector("#persAvBox").scrollIntoView({ block: "start" }); } }, 1300); // &pers=amd|amd_fg_mvfg|nvidia_com_arquivos|nvidia_sem_arquivos|intel
    if (tela === "jogo_erro") setTimeout(() => handlers.jogo_fim({ payload: -1073741819 }), 1300);
    if (tela === "parado") setTimeout(() => { vel.t = performance.now() - 6000; desenharAndamento(); }, 1700); // a conexão parou
    if (demo === "shaders_custo") setTimeout(() => {
      terminarShaders(); comecarShaders("primeira"); shaders.inicio -= 300000;
      passoShaders({ fase: "montando", feito: 4100, total: 60619, pct: 41, resta: Number(q.get("resta") ?? 407) });
    }, 900);
    if (demo === "shaders_continua") setTimeout(() => { terminarShaders(); avisoAoJogar = "continua"; comecarShaders("aquecer"); passoShaders({ fase: "fila", total: 83510 }); passoShaders({ fase: "montando", feito: 9000, total: 83510 }); }, 900);
    if (demo === "shaders_driver") setTimeout(() => { terminarShaders(); avisoAoJogar = "driver"; comecarShaders("aquecer"); passoShaders({ fase: "montando", feito: 9000, total: 60619, pct: 12 }); }, 900);
    if (demo === "shaders_cache") setTimeout(() => { passoShaders({ fase: "montando", feito: 40, total: 60619, pct: 3 }); passoShaders({ fase: "cache_frio" }); }, 900);
    if (demo === "jogando") setTimeout(() => { jogoPerfil = "leve"; jogoPrimeira = tela === "primeira"; desenhar(); }, 900);
    if (tela === "conta" || tela === "conta_ctl" || tela === "conta_prep") setTimeout(() => { if (tela === "conta_ctl") usarEntrada("ps5"); if (tela === "conta_tec") usarEntrada("teclado"); avisoConta(tela === "conta_prep"); }, 1300);
    if (tela === "erro") setTimeout(() => recado(t("erro.dump_nao_achado"), true), 1300);
    if (demo === "primeira") setTimeout(() => comecarShaders("primeira"), 1000);
  });

  // confere a tela atual: texto cortado, vazando, sobreposto ou fora da janela (usado por tools/telas.mjs)
  window.VBLANK_CHECAR = () => {
    const ruins = [], nome = (el) => `${el.id || el.className}:${el.textContent.trim().slice(0, 30)}`;
    const raiz = document.querySelector(".detalhes.on, .idiomas.on, .apr.on");
    const visivel = (el) => el.getClientRects().length && getComputedStyle(el).visibility !== "hidden" && el.textContent.trim() && (!raiz || raiz.contains(el));
    const els = [...document.querySelectorAll(".nome,.titulo,.texto,.numero,.principal,.secundaria,.opcao,.qual-desc,.medidas span,.estado,.versao,.novo,.dica,.btn,.btn-idioma,.recado.on,.btn-recado,.det-tit,.det-sub,.det-txt,.linha b,.linha p,.faq summary,.abertura-txt.on,.apr-p,.apr-passo,.apr-faca,.apr-desenho figcaption,.apr-pe .btn,.menu-btn,.dica-menu,.pers-nome,.pers-desc,.pers-op,.pers-motivo,.pers-aviso,.pers-tag")].filter(visivel);
    for (const el of els) {
      // o anel de foco (::after) fica fora da caixa de propósito: mede só o texto
      const faixa = document.createRange(); faixa.selectNodeContents(el);
      const r = el.getBoundingClientRect(), x = faixa.getBoundingClientRect();
      if (x.right > r.right + 1.5 || x.left < r.left - 1.5) ruins.push("largo " + nome(el));
      if (r.left < -1 || r.right > innerWidth + 1) ruins.push("fora " + nome(el));
      if (!raiz && (r.top < -1 || r.bottom > innerHeight + 1)) ruins.push("fora " + nome(el));
    }
    const chave = (raiz || document.querySelector("#janela")).textContent.match(/\{[a-z_]+\}/); if (chave) ruins.push("texto com chave sobrando " + chave[0]); // PC2, 13/12: "aperte {seta}"
    if (!raiz) { // blocos que não podem se encostar
      const caixas = [".barra", ".recado.on", ".tela.on .alto > *", ".tela.on .baixo > *", ".pe > .estado", ".pe > .versao", ".pe > .novo", ".pe > .dicas"]
        .flatMap((c) => [...document.querySelectorAll(c)]).filter((e) => e.getClientRects().length && e.textContent.trim()).map((e) => [e, e.getBoundingClientRect()]);
      caixas.forEach(([e, a], i) => caixas.slice(i + 1).forEach(([f, b]) => {
        if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) ruins.push(`encosta ${e.className} x ${f.className}`);
      }));
    }
    // a foto do PC2 (13/12): o conteúdo passava por cima do rodapé. Mede letra contra letra, na tela inteira.
    for (const m of document.querySelectorAll(".tela.on .alto, .tela.on .baixo")) if (!raiz && m.scrollHeight > m.clientHeight + 1) ruins.push(`não cabe ${m.className} (+${m.scrollHeight - m.clientHeight}px)`);
    const folhas = [], anda = document.createTreeWalker(raiz || document.querySelector("#janela"), NodeFilter.SHOW_TEXT);
    while (anda.nextNode()) {
      if (/^[a-z]+(\.[a-z0-9_]+)+$/.test(anda.currentNode.textContent.trim()) && !/^vblank\./.test(anda.currentNode.textContent.trim())) ruins.push("texto sem tradução " + anda.currentNode.textContent.trim()); // PC1, 13/12: "chk.build.feito"
      const n = anda.currentNode, p = n.parentElement;
      if (!n.textContent.trim() || !p.getClientRects().length || getComputedStyle(p).visibility === "hidden" || (raiz && p.closest("svg"))) continue;
      const fx = document.createRange(); fx.selectNodeContents(n);
      let corte = p; while (corte && getComputedStyle(corte).overflowY === "visible") corte = corte.parentElement; // o que o bloco esconde não aparece na tela
      const lim = corte ? corte.getBoundingClientRect() : { top: 0, bottom: innerHeight };
      for (const c of fx.getClientRects()) { const r = { left: c.left, right: c.right, top: Math.max(c.top, lim.top), bottom: Math.min(c.bottom, lim.bottom), width: c.width, height: c.height }; if (r.width > 1 && r.bottom > r.top) folhas.push([n, r]); }
    }
    if (!raiz) folhas.forEach(([n, a], i) => folhas.slice(i + 1).forEach(([o, b]) => {
      if (n !== o && Math.min(a.right, b.right) - Math.max(a.left, b.left) > 2 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > Math.min(a.height, b.height) * .34) ruins.push(`texto em cima de texto: ${n.textContent.trim().slice(0, 24)} x ${o.textContent.trim().slice(0, 24)}`);
    }));
    const cortado = document.querySelector("#andTxt"); // só as novidades compridas podem ser cortadas
    if (shaders && cortado && cortado.scrollHeight > cortado.clientHeight + 2) ruins.push("cortado " + nome(cortado));
    if (/\.\.\.|…/.test(document.body.innerText)) ruins.push("reticências");
    if (document.body.classList.contains("sem-cena")) ruins.push("sem cena");
    return ruins;
  };

  // ?foco=<seletor>&entrada=xbox|ps|teclado: foco num elemento, para prints
  if (q.get("foco")) setTimeout(() => { usarEntrada(q.get("entrada") || "teclado"); document.querySelector(q.get("foco"))?.focus(); }, 1500);

  // controle simulado para os testes: window.VBLANK_PAD("xbox"|"ps") devolve quem aperta os botões
  window.VBLANK_PAD = (tipo) => {
    const falso = {
      id: tipo === "ps" ? "DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)" : "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)",
      index: 0, connected: true, mapping: "standard", axes: [0, 0, 0, 0],
      buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })),
    };
    navigator.getGamepads = () => [falso];
    window.dispatchEvent(new Event("gamepadconnected"));
    const botoes = { ok: 0, voltar: 1, cima: 12, baixo: 13, esq: 14, dir: 15 };
    return (b) => { falso.buttons[botoes[b]].pressed = true; setTimeout(() => { falso.buttons[botoes[b]].pressed = false; }, 90); };
  };

  // controle simulado de qualquer família, com todos os botões e eixos nas mãos de quem testa
  const IDS = {
    xbox: "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)", ps4: "Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 09cc)",
    ps5: "DualSense Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 0ce6)", switch: "Pro Controller (STANDARD GAMEPAD Vendor: 057e Product: 2009)",
    "8bitdo": "8BitDo Pro 2 (STANDARD GAMEPAD Vendor: 2dc8 Product: 6006)", generico: "USB Gamepad (Vendor: 1234 Product: abcd)",
  };
  window.VBLANK_PADX = (fam) => {
    const falso = { id: IDS[fam] || fam, index: 0, connected: true, mapping: "standard", axes: [0, 0, 0, 0], buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })) };
    navigator.getGamepads = () => [falso];
    window.dispatchEvent(new Event("gamepadconnected"));
    return falso;
  };
  // ?menu=1 (build com menu) ou ?menu=novo (e ainda não viu a apresentação)
  // ?apr=teclado|controle&fam=xbox|ps4|ps5|switch|8bitdo|generico&passo=1|2|3: abre a apresentação direto, para prints
  if (q.get("apr")) window.addEventListener("load", () => setTimeout(() => {
    if (q.get("apr") === "controle") VBLANK_PADX(q.get("fam") || "xbox");
    Apresenta.abrir({ modo: q.get("apr"), fam: q.get("fam") || undefined, passo: Number(q.get("passo")) || 1 });
  }, 900));

  // fecha o jogo de mentira (testes do ciclo jogar, shaders, jogo aberto e volta)
  window.VBLANK_FIM = (codigo) => { respostas.conferir.jogo_aberto = false; handlers.jogo_fim({ payload: codigo }); };
  // repete a contagem de um log de verdade e devolve o que a tela mostrou a cada passo
  window.VBLANK_SHADERS = (passos) => {
    terminarShaders(); comecarShaders("aquecer");
    return passos.map((p) => { handlers.shaders_passo({ payload: p }); return document.querySelector("#andNum").textContent; });
  };
  const supDemo = q.get("sup") === "resposta" ? [{ codigo: "VB-H4N8P", em: 1797000000, tipo: "lento", texto: "No centro da cidade o jogo cai muito. <b>Tem jeito?</b>", resposta: "Tem sim! Na versão nova o perfil Leve ficou mais rápido aí. Atualize e conte para a gente.", respondida: 1797100000 }] : [];
  if (q.get("sup") === "resposta") localStorage.setItem("vblank.suporte", "1");
  let persDemo = null, avDemo = null, ajudaDemo = null;
  window.VBLANK_DEMO = {
    invoke: (cmd, args) => {
      // atualizando: a abertura nunca termina (o processo real fecharia e reabriria)
      if (cmd === "abertura") return tela === "atualizando" ? new Promise(() => {}) : Promise.resolve("em_dia");
      if (cmd === "jogar_agora") { // no roteiro gravado: monta shaders e abre
        respostas.conferir.jogo_aberto = true;
        for (let i = 0; i <= 8; i++) emitir("shaders_passo", { fase: "montando", feito: i * 10400, total: 83510 }, 250 + i * 250);
        return Promise.resolve({ aquecimento: "aquecer" });
      }
      // Personalizado: as telas de exemplo saem do código de verdade (personalizado-exemplos.json, conferido por um teste do núcleo)
      if (cmd === "personalizado_painel" || cmd === "personalizado_salvar") {
        return fetch("personalizado-exemplos.json").then((r) => r.json()).then((todos) => {
          const base = persDemo || (persDemo = todos[q.get("pers") || "amd"]);
          if (cmd === "personalizado_salvar") {
            const e = args.escolhas;
            persDemo = { ...base, escolhas: e, linhas: base.linhas.map((l) => ({ ...l, escolhido: typeof e[l.id] === "boolean" ? (e[l.id] ? "on" : "off") : (l.id in e ? e[l.id] : l.escolhido) })) };
          }
          return JSON.parse(JSON.stringify(persDemo));
        });
      }
      if (cmd === "personalizado_avancadas" || cmd === "personalizado_definir" || cmd === "personalizado_voltar") {
        avDemo = avDemo || { atual: { shadow_particle_shadows: "off", shadow_grass_shadows: "low", fur_display_quality: "low" }, recomendado: { shadow_particle_shadows: "off", shadow_grass_shadows: "low", fur_display_quality: "low" }, mudados: [], sem_rt: q.get("gpu") === "gtx" };
        if (cmd === "personalizado_definir") {
          const k = args.chave;
          if (args.valor == null || args.valor === avDemo.recomendado[k]) { avDemo.atual[k] = avDemo.recomendado[k] ?? "default"; avDemo.mudados = avDemo.mudados.filter((x) => x !== k); }
          else { avDemo.atual[k] = args.valor; if (!avDemo.mudados.includes(k)) avDemo.mudados.push(k); }
        }
        if (cmd === "personalizado_voltar") { avDemo.atual = { ...avDemo.recomendado }; avDemo.mudados = []; }
        if (q.get("mudou") === "1" && !avDemo.mudados.length && cmd === "personalizado_avancadas") { avDemo.atual.shadow_particle_shadows = "high"; avDemo.atual.texture_detail = "full"; avDemo.mudados = ["shadow_particle_shadows", "texture_detail"]; }
        if (cmd === "personalizado_voltar") return fetch("personalizado-exemplos.json").then((r) => r.json()).then((todos) => JSON.parse(JSON.stringify((persDemo = todos[q.get("pers") || "amd"]))));
        return Promise.resolve(JSON.parse(JSON.stringify(avDemo)));
      }
      // relatórios: ?convite=1 mostra o convite, ?convite=sim já aceito com um relatório enviado
      if (cmd === "ajuda" || cmd === "ajudar" || cmd === "ajuda_apagar") {
        const c = q.get("convite");
        ajudaDemo = ajudaDemo || { disponivel: !!c, resposta: c === "sim" ? true : null, ultimo: c === "sim" ? "launcher 0.3.1, build 0.2.0\nWindows 11 Pro 26200, GeForce RTX 4060 Laptop, 8 GB\nshaders: disse 13 min, levou 13 min" : null, partida: q.get("partida") === "1" ? "{ \"build\": \"0.2.0\" }" : null };
        if (cmd === "ajudar") ajudaDemo.resposta = args.sim;
        if (cmd === "ajuda_apagar") ajudaDemo.ultimo = null;
        return Promise.resolve({ ...ajudaDemo });
      }
      // suporte: ?sup=resposta já tem conversa; ?sup=falha não consegue mandar
      if (cmd === "suporte_enviar") return q.get("sup") === "falha" ? Promise.reject({ codigo: "rede", detalhe: "" }) : Promise.resolve((supDemo.unshift({ codigo: "VB-7KQ2M", em: 1797170000, tipo: args.tipo, texto: args.texto, resposta: null, respondida: null }), "VB-7KQ2M"));
      if (cmd === "suporte_respostas") return Promise.resolve([...supDemo]);
      if (cmd === "inicial") return fetch("idiomas.json").then((r) => r.json()).then((l) => ({ ...respostas.inicial, idiomas: l.map((i) => i.codigo) }));
      return Promise.resolve(cmd in respostas ? JSON.parse(JSON.stringify(respostas[cmd])) : null);
    },
    listen: async (ev, fn) => { handlers[ev] = fn; },
  };
})();
