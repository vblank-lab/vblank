// Apresentação do menu de mods: 3 passos curtos, com pular. Desenhos 2D nossos (teclado e controles) que acendem
// quando a pessoa aperta de verdade, e uma telinha do jogo onde o menu abre e fecha.
// Só aparece quando a build instalada traz o menu (perfis.json: "menu_de_mods"); antes disso nada disto existe na tela.
// Movimento só em transform e opacity; sem nada rodando enquanto a janela está fechada ou escondida.
"use strict";
const Apresenta = (() => {
  const U = 41, K = 36; // teclado: passo e tamanho da tecla
  let el = null, passo = 1, modo = "teclado", fam = "xbox", aberta = false, menuAberto = true, linha = 0, aba = 0, ultimoToque = 0;
  const lig = [false, false, false, false, false];
  let timers = [], seguro = null, seg = { t0: 0, ativo: false, feito: false, raf: 0 }, apertados = new Set();

  const $a = (s) => el.querySelector(s);
  const html = (s) => { const d = document.createElement("template"); d.innerHTML = s.trim(); return d.content.firstElementChild; };
  const rm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
  const dorme = (fn, ms) => { const id = setTimeout(fn, ms); timers.push(id); return id; };
  const limpa = () => { timers.forEach(clearTimeout); timers = []; };

  // ------------------------------------------------------------ desenhos
  const seta = (dir, w) => `<path class="marca" transform="translate(${w / 2} ${K / 2}) rotate(${{ up: 0, right: 90, down: 180, left: 270 }[dir]})" d="M0 -7 L8 6 L-8 6Z"/>`;
  function svgTeclado() {
    const t = (code, x, y, w, rotulo, extra = "") =>
      `<g class="k ${extra}" data-code="${code}" transform="translate(${x * U} ${y * U})"><g class="cap"><rect width="${w * U - 5}" height="${K}" rx="7"/>${rotulo.startsWith("<") ? rotulo : `<text x="${(w * U - 5) / 2}" y="${K / 2 + 5}">${rotulo}</text>`}</g></g>`;
    let s = t("Escape", 0, 0, 1, "Esc");
    [[1.5, 1], [5.75, 5], [10, 9]].forEach(([x0, n0]) => { for (let i = 0; i < 4; i++) s += t(`F${n0 + i}`, x0 + i, 0, 1, `F${n0 + i}`, n0 + i === 4 ? "f4" : ""); });
    s += t("Tab", 0, 1.4, 1.5, "Tab");
    [..."QWERTYUIOP"].forEach((c, i) => (s += t(`Key${c}`, 1.5 + i, 1.4, 1, c)));
    [..."ASDFGHJKL"].forEach((c, i) => (s += t(`Key${c}`, 1.75 + i, 2.4, 1, c)));
    s += t("Enter", 10.75, 2.4, 2.25, "Enter");
    [..."ZXCVBNM"].forEach((c, i) => (s += t(`Key${c}`, 2.25 + i, 3.4, 1, c)));
    s += t("Space", 3, 4.4, 6, "");
    s += t("ArrowUp", 12, 3.4, 1, seta("up", U - 5));
    s += t("ArrowLeft", 11, 4.4, 1, seta("left", U - 5)) + t("ArrowDown", 12, 4.4, 1, seta("down", U - 5)) + t("ArrowRight", 13, 4.4, 1, seta("right", U - 5));
    return `<svg viewBox="-2 -2 ${15 * U + 4} ${5.4 * U + 4}" class="des des-teclado" role="img" aria-labelledby="aprDesRot">${s}</svg>`;
  }

  // ------------------------------------------------------------ controles: uma silhueta para cada família
  // Tela de 520 x 306. Todo nome fica fora do corpo, ligado ao botão por uma linha fina; nada de texto em cima de botão.
  const FORMA = {
    triangulo: (s = 1) => `<path class="marca" transform="scale(${s})" d="M0 -6.5 L6.5 4.5 L-6.5 4.5Z"/>`,
    circulo: (s = 1) => `<circle class="marca" r="${6 * s}"/>`,
    cruz: (s = 1) => `<path class="marca" transform="scale(${s})" d="M-5 -5L5 5M5 -5L-5 5"/>`,
    quadrado: (s = 1) => `<rect class="marca" x="${-5 * s}" y="${-5 * s}" width="${10 * s}" height="${10 * s}"/>`,
  };
  const CORPOS = {
    xbox: "M150 62 C180 48 340 48 370 62 C400 70 418 130 414 190 C410 235 392 262 368 262 C346 262 334 238 318 214 C306 196 292 190 270 190 L250 190 C228 190 214 196 202 214 C186 238 174 262 152 262 C128 262 110 235 106 190 C102 130 120 70 150 62Z",
    switch: "M138 58 C170 50 350 50 382 58 C406 64 416 110 414 168 C412 222 400 264 372 266 C352 268 340 246 330 228 C322 212 312 206 296 206 L224 206 C208 206 198 212 190 228 C180 246 168 268 148 266 C120 264 108 222 106 168 C104 110 114 64 138 58Z",
    generico: "M142 60 C176 50 344 50 378 60 C404 68 414 118 412 176 C410 226 396 262 366 262 C344 262 332 240 322 222 C314 208 304 202 290 202 L230 202 C216 202 206 208 198 222 C188 240 176 262 154 262 C124 262 110 226 108 176 C106 118 116 68 142 60Z",
    ps4: "M150 70 C180 56 340 56 370 70 C392 80 400 110 404 150 C410 200 410 262 384 272 C360 278 344 240 326 210 C318 198 306 194 292 194 L228 194 C214 194 202 198 194 210 C176 240 160 278 136 272 C110 262 110 200 116 150 C120 110 128 80 150 70Z",
    ps5: "M138 66 C176 48 344 48 382 66 C412 78 430 132 426 192 C422 238 402 264 376 264 C352 264 340 242 324 218 C314 204 300 198 282 198 L238 198 C220 198 206 204 196 218 C180 242 168 264 144 264 C118 264 98 238 94 192 C90 132 108 78 138 66Z",
    "8bitdo": "M160 74 C190 64 330 64 360 74 C384 80 394 110 392 150 C390 205 380 246 350 248 C326 250 316 226 306 210 C300 200 292 198 280 198 L240 198 C228 198 220 200 214 210 C204 226 194 250 170 248 C140 246 130 205 128 150 C126 110 136 80 160 74Z",
  };
  const ASSIM = { ls: [174, 110], dp: [210, 168], fc: [348, 112], rs: [312, 168], v: [232, 112], m: [288, 112], b: [138, 222, 298, 382], t: [150, 210, 310, 370], anel: [262, 158] };
  const MODELOS = {
    xbox: { ...ASSIM },
    switch: { ...ASSIM, v: [232, 106], m: [288, 106] },
    generico: { ...ASSIM, dp: [212, 166], rs: [310, 166] },
    ps4: { sy: 6, ls: [220, 166], rs: [300, 166], dp: [168, 116], fc: [352, 120], v: [206, 92], m: [314, 92], b: [140, 198, 322, 380], t: [150, 190, 330, 370], anel: [260, 150], pad: [230, 74, 60, 46] },
    ps5: { sy: 2, ls: [222, 170], rs: [298, 170], dp: [166, 118], fc: [354, 122], v: [206, 94], m: [314, 94], b: [134, 198, 322, 386], t: [146, 190, 330, 374], anel: [260, 152], pad: [228, 72, 64, 52] },
    "8bitdo": { sy: 16, ls: [218, 166], rs: [302, 166], dp: [178, 120], fc: [342, 122], v: [238, 124], m: [282, 124], b: [150, 206, 314, 370], t: [160, 200, 320, 360], anel: [260, 156] },
  };
  const LETRAS = { xbox: ["A", "B", "X", "Y"], nintendo: ["B", "A", "Y", "X"] };

  function svgControle(f) {
    const g = Disp.grupo(f), M = MODELOS[f] || MODELOS.generico, ps = g === "ps", sw = f === "switch";
    const nome = Disp.nomes(f);
    const [fx, fy] = M.fc, [dx, dy] = M.dp, R = 12;
    // glifo de um botão da direita: formas no PlayStation, letras nos outros
    const marcaFace = (i, s = 1) => (ps ? [FORMA.cruz, FORMA.circulo, FORMA.quadrado, FORMA.triangulo][i](s) : `<text class="letra" y="${5 * s}" style="font-size:${14 * s}px">${LETRAS[g === "nintendo" ? "nintendo" : "xbox"][i]}</text>`);
    const faces = [["fb", 0, 24], ["fr", 24, 0], ["fl", -24, 0], ["ft", 0, -24]].map(([p, ox, oy], i) => `<g class="p" data-p="${p}" transform="translate(${fx + ox} ${fy + oy})"><circle class="forma" r="${R}"/>${marcaFace(i)}</g>`).join("");
    const cruz = [["up", -8, -22, 16, 18], ["down", -8, 4, 16, 18], ["left", -22, -8, 18, 16], ["right", 4, -8, 18, 16]]
      .map(([p, x, y, w, h]) => `<g class="p" data-p="${p}"><rect class="forma" x="${dx + x}" y="${dy + y}" width="${w}" height="${h}" rx="3.5"/></g>`).join("");
    const stick = (p, [x, y]) => `<g class="p" data-p="${p}"><circle class="forma base" cx="${x}" cy="${y}" r="22"/><g class="mira"><circle class="forma topo" cx="${x}" cy="${y}" r="13"/></g></g>`;
    const cent = (p, [x, y], i) => {
      if (ps) return `<g class="p" data-p="${p}"><rect class="forma" x="${x - 5}" y="${y - 9}" width="10" height="18" rx="5"/></g>`;
      return `<g class="p" data-p="${p}"><circle class="forma" cx="${x}" cy="${y}" r="8.5"/>${sw ? (i ? `<path class="marca" d="M${x - 3.5} ${y}h7M${x} ${y - 3.5}v7"/>` : `<path class="marca" d="M${x - 3.5} ${y}h7"/>`) : ""}</g>`;
    };
    const [bl0, bl1, br0, br1] = M.b, [tl0, tl1, tr0, tr1] = M.t, sy = M.sy || 0;
    // gatilhos presos atrás dos ombros, e ombros presos ao corpo (o corpo é opaco e cobre a parte de baixo deles)
    const ombros = `<g class="p" data-p="lt"><rect class="forma" x="${tl0}" y="${18 + sy}" width="${tl1 - tl0}" height="26" rx="9"/></g><g class="p" data-p="rt"><rect class="forma" x="${tr0}" y="${18 + sy}" width="${tr1 - tr0}" height="26" rx="9"/></g>
      <g class="p" data-p="lb"><rect class="forma" x="${bl0}" y="${34 + sy}" width="${bl1 - bl0}" height="26" rx="10"/></g><g class="p" data-p="rb"><rect class="forma" x="${br0}" y="${34 + sy}" width="${br1 - br0}" height="26" rx="10"/></g>`;
    let extra = "";
    if (M.pad) {
      const [px, py, pw, ph] = M.pad;
      extra = `<rect class="forma fixo" x="${px}" y="${py}" width="${pw}" height="${ph}" rx="9"/>` + (f === "ps4" ? `<path class="marca fixo" d="M${px + 14} ${py - 3}h${pw - 28}"/>` : `<circle class="marca fixo" cx="${px + pw / 2}" cy="${py + ph + 7}" r="2"/>`);
    }
    // PS5: duas cores. A faixa escura do meio é recortada pelo contorno do corpo.
    const duas = f === "ps5" ? `<clipPath id="aprRecorte"><path d="${CORPOS.ps5}"/></clipPath><path class="faixa" clip-path="url(#aprRecorte)" d="M190 40 L330 40 L338 96 C340 150 334 198 290 204 L230 204 C186 198 180 150 182 96Z"/>` : "";
    // nomes: sempre fora do corpo, com uma linha fina até o botão (a mesma regra em todos os modelos)
    const rot = (id, linha, x, y, ancora, conteudo) => `<g class="rot" data-r="${id}"><path class="lin" d="${linha}"/><g class="rot-txt" transform="translate(${x} ${y})" style="--a:${ancora}">${conteudo}</g></g>`;
    const tx = (s, a) => `<text class="leg" text-anchor="${a}" y="4.5">${s}</text>`;
    // botão de confirmar e de voltar: quem está embaixo (fb) e quem está à direita (fr)
    const okP = Disp.confirma(f) ? "fr" : "fb", voP = Disp.volta(f) ? "fr" : "fb";
    const pos = (p) => (p === "fb" ? [fx, fy + 24, 0] : [fx + 24, fy, 1]);
    const glifoDe = (p) => (ps ? (p === "fb" ? `<g transform="translate(6 0)">${FORMA.cruz(1.1)}</g>` : `<g transform="translate(6 0)">${FORMA.circulo(1.1)}</g>`) : tx(p === "fb" ? (g === "nintendo" ? "B" : "A") : (g === "nintendo" ? "A" : "B"), "start"));
    const lado = (p) => { const [x, y] = pos(p); return rot(p === okP ? "ok" : "voltar", `M${x + R + 2} ${y}H${438}`, 442, y, "start", glifoDe(p)); };
    const setas = `<g transform="translate(-6 0)">${[-1, 1].map((d) => `<path class="marca cheio" transform="translate(0 ${d * 8}) scale(1 ${-d})" d="M0 -5 L5.5 3 L-5.5 3Z"/>`).join("")}</g>`;
    // os dois nomes do meio se afastam para os lados, para nunca se tocarem (Select e Start, Create e Options)
    const topo = (id, [x, y], rotulo, lado) => rot(id, `M${x} ${y - 11}V14`, x + lado * 4, 6, lado < 0 ? "end" : "start", tx(rotulo, lado < 0 ? "end" : "start"));
    const nomes = [
      topo("view", M.v, nome.combo[0], -1), topo("menu", M.m, nome.combo[1], 1),
      rot("lb", `M${bl0} ${46 + sy}H96`, 90, 46 + sy, "end", tx(nome.lb, "end")),
      rot("rb", `M${br1} ${46 + sy}H424`, 430, 46 + sy, "start", tx(nome.rb, "start")),
      rot("dp", `M${dx - 22} ${dy}H96`, 90, dy, "end", `<g transform="translate(-6 0)">${setas}</g>`),
      lado("fb"), lado("fr"),
    ].join("");
    return `<svg viewBox="0 -8 520 314" class="des des-controle ${f}" role="img" aria-labelledby="aprDesRot">
      ${ombros}<path class="corpo" d="${CORPOS[f] || CORPOS.generico}"/>${duas}${extra}${cruz}${stick("ls", M.ls)}${stick("rs", M.rs)}${faces}${cent("view", M.v, 0)}${cent("menu", M.m, 1)}
      <g class="anel"><circle class="trilho" cx="${M.anel[0]}" cy="${M.anel[1]}" r="14"/><circle class="enche" cx="${M.anel[0]}" cy="${M.anel[1]}" r="14" transform="rotate(-90 ${M.anel[0]} ${M.anel[1]})"/></g>${nomes}</svg>`;
  }
  const nomes_ = () => Disp.nomes(fam);

  // ------------------------------------------------------------ montagem
  const TXT = (k, v) => t(k, v);
  function montar() {
    el = html(`<div class="apr" id="apresenta" role="dialog" aria-modal="true" aria-labelledby="aprTit" inert>
      <div class="apr-caixa">
        <div class="apr-topo">
          <p class="apr-passo" id="aprPasso" aria-live="polite"></p>
          <ol class="apr-pontos" aria-hidden="true"><li></li><li></li><li></li></ol>
          <button class="f btn apr-pular" id="aprPular"></button>
        </div>
        <div class="apr-palco" id="aprPalco">
          <figure class="apr-desenho"><div id="aprDes"></div><figcaption id="aprDesRot"></figcaption></figure>
          <div class="apr-tela aberto" id="aprTela" role="img">
            <i class="apr-sol"></i><i class="apr-morro"></i><i class="apr-chao"></i>
            <div class="apr-menu">
              <div class="apr-abas"><b class="on"></b><b></b><b></b><b></b></div>
              <div class="apr-linhas"><i class="apr-sel"></i>${[0, 1, 2, 3, 4].map(() => `<p><span></span><u><s></s></u></p>`).join("")}</div>
            </div>
            <i class="apr-ok" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg></i>
          </div>
        </div>
        <div class="apr-texto" id="aprTexto">
          <h2 class="det-tit" id="aprTit"></h2>
          <p class="apr-p" id="aprTxt"></p>
          <p class="apr-p apr-faca" id="aprFaca" aria-live="polite"></p>
        </div>
        <div class="apr-pe">
          <div class="apr-troca" id="aprTroca" role="radiogroup"></div>
          <div class="apr-acoes">
            <button class="f secundaria" id="aprVoltar"></button>
            <button class="f principal" id="aprProx"></button>
          </div>
        </div>
      </div></div>`);
    document.body.append(el);
    $a("#aprPular").addEventListener("click", () => fechar());
    $a("#aprVoltar").addEventListener("click", () => ir(passo - 1));
    $a("#aprProx").addEventListener("click", () => (passo >= 3 ? fechar() : ir(passo + 1)));
    el.addEventListener("fechou", parou);
    el.addEventListener("click", (e) => { if (e.target === el) fechar(); });
  }

  function trocaTeclado() {
    const box = $a("#aprTroca");
    box.setAttribute("aria-label", t("apr.mostrar"));
    const opcoes = [["teclado", t("apr.disp.teclado")], ["controle", Disp.TODAS.includes(fam) && modo === "controle" ? t(`apr.disp.${fam}`) : t("apr.disp.controle")]];
    box.replaceChildren(...opcoes.map(([id, nome]) => {
      const b = document.createElement("button");
      b.className = "f btn";
      b.setAttribute("role", "radio");
      b.setAttribute("aria-checked", String(modo === id));
      b.textContent = nome;
      b.addEventListener("click", () => { if (modo !== id) { modo = id; desenhar(true); } });
      return b;
    }));
  }

  function textos() {
    const n = nomes_(), c = Disp.combo(fam), pad = modo === "controle", v = { tecla: "F4", seta: document.documentElement.dir === "rtl" ? "←" : "→", combo: c, ok: n.ok, voltar: n.voltar, lb: n.lb, rb: n.rb };
    $a("#aprPasso").textContent = t("apr.passo", { n: passo, total: 3 });
    $a("#aprPular").textContent = t("apr.pular");
    $a("#aprVoltar").textContent = t("apr.voltar");
    $a("#aprProx").textContent = t(passo >= 3 ? "apr.entendi" : "apr.proximo");
    $a("#aprVoltar").style.visibility = passo === 1 ? "hidden" : "visible";
    $a("#aprTit").textContent = t(`apr.${passo}.tit`);
    $a("#aprTxt").textContent = t(passo === 3 ? "apr.3.txt" : `apr.${passo}.${pad ? "ctl" : "tec"}`, v);
    $a("#aprFaca").textContent = passo === 1 ? t(`apr.1.faca_${pad ? "ctl" : "tec"}`, v) : passo === 2 ? t("apr.2.faca") : "";
    const nome = pad ? t(`apr.disp.${fam}`) : t("apr.disp.teclado");
    $a("#aprDesRot").textContent = nome;
    const tela = $a("#aprTela");
    tela.setAttribute("aria-label", t("apr.tela_aria"));
    $a("#aprDes").setAttribute("aria-label", pad ? t("apr.des_ctl", { nome, combo: c }) : t("apr.des_tec"));
    document.querySelectorAll("#apresenta .apr-pontos li").forEach((li, i) => li.classList.toggle("on", i + 1 === passo));
    trocaTeclado();
  }

  // refaz o desenho do aparelho (só quando o aparelho muda); os destaques mudam sem refazer
  function desenhar(refaz) {
    const caixa = $a("#aprDes");
    if (refaz || !caixa.firstElementChild) caixa.innerHTML = modo === "teclado" ? svgTeclado() : svgControle(fam);
    el.dataset.modo = modo;
    el.dataset.passo = String(passo);
    textos();
    // destaques: o que a pessoa deve apertar neste passo
    el.querySelectorAll(".alvo").forEach((x) => x.classList.remove("alvo"));
    const marca = (sel) => el.querySelectorAll(sel).forEach((x) => x.classList.add("alvo"));
    if (passo === 1) marca(modo === "teclado" ? '[data-code="F4"]' : '[data-p="view"], [data-p="menu"]');
    if (passo === 2) marca(modo === "teclado"
      ? '[data-code="ArrowUp"], [data-code="ArrowDown"], [data-code="Enter"], [data-code="Escape"], [data-code="KeyQ"], [data-code="KeyE"]'
      : '[data-p="up"], [data-p="down"], [data-p="fb"], [data-p="fr"], [data-p="lb"], [data-p="rb"]');
    // no passo 2 o "confirmar" e o "voltar" dependem do controle (no Switch o A fica à direita)
    if (passo === 2 && modo === "controle") {
      el.querySelectorAll('[data-p="fb"], [data-p="fr"]').forEach((x) => x.classList.remove("alvo"));
      marca(`[data-p="${Disp.confirma(fam) ? "fr" : "fb"}"], [data-p="${Disp.volta(fam) ? "fr" : "fb"}"]`);
    }
    // nomes visíveis: só os dos botões que o passo cita (o resto do desenho fica limpo)
    const citados = passo === 1 ? ["view", "menu"] : passo === 2 ? ["dp", "ok", "voltar", "lb", "rb"] : [];
    el.querySelectorAll(".rot").forEach((r) => r.classList.toggle("vis", citados.includes(r.dataset.r)));
    const svg = $a("#aprDes svg");
    if (svg) svg.classList.toggle("tem-alvo", !!el.querySelector(".alvo"));
    // no passo 2 a telinha é a área de treino: tem o foco, e as teclas dela são do treino, não da janela
    const zona = $a("#aprTela");
    zona.classList.toggle("f", passo === 2);
    if (passo === 2) { zona.tabIndex = 0; zona.setAttribute("role", "group"); zona.setAttribute("aria-label", t("apr.treino")); }
    else { zona.removeAttribute("tabindex"); zona.setAttribute("role", "img"); zona.setAttribute("aria-label", t("apr.tela_aria")); }
    mostraMenu(passo === 3 ? false : passo === 2 ? true : menuAberto);
    $a("#aprPalco").classList.toggle("pronto", passo === 3);
    parar(); demo();
  }

  // ------------------------------------------------------------ a telinha
  function mostraMenu(on) {
    menuAberto = on;
    $a("#aprTela").classList.toggle("aberto", on);
  }
  function pintaLinhas() {
    const larg = [[.62, .5, .74, .4, .56], [.45, .7, .38, .66, .52], [.58, .36, .6, .72, .44], [.5, .64, .48, .34, .7]][aba];
    $a(".apr-linhas").style.setProperty("--i", linha);
    $a(".apr-linhas").querySelectorAll("p").forEach((p, i) => {
      p.firstElementChild.style.setProperty("--w", larg[i]);
      p.classList.toggle("lig", lig[i]);
      p.classList.toggle("sel", i === linha);
    });
    $a(".apr-abas").querySelectorAll("b").forEach((b, i) => b.classList.toggle("on", i === aba));
  }

  // uma ação do menu, vinda de um aperto de verdade ou da demonstração
  function agir(a, real) {
    if (a === "alternar") { mostraMenu(!menuAberto); if (real && passo === 1) feito(); return; }
    if (!menuAberto) return;
    if (a === "cima") linha = (linha + 4) % 5;
    else if (a === "baixo") linha = (linha + 1) % 5;
    else if (a === "ok") lig[linha] = !lig[linha];
    else if (a === "lb") aba = (aba + 3) % 4;
    else if (a === "rb") aba = (aba + 1) % 4;
    else if (a === "voltar") { mostraMenu(false); return; }
    pintaLinhas();
  }
  function feito() {
    $a("#aprFaca").textContent = t("apr.1.fez");
    $a("#aprFaca").classList.add("fez");
  }

  // ------------------------------------------------------------ luz nos desenhos
  const luz = (sel, on) => el.querySelectorAll(sel).forEach((x) => x.classList.toggle("on", on));
  const POR_TECLA = { ArrowUp: "cima", ArrowDown: "baixo", Enter: "ok", Escape: "voltar", KeyQ: "lb", KeyE: "rb", F4: "alternar" };
  function tecla(ev, baixo) {
    if (!aberta || !el) return;
    if (baixo) toque(); // primeiro cala a demonstração, depois acende a tecla de verdade
    luz(`[data-code="${ev.code}"]`, baixo);
    if (baixo && !ev.repeat) {
      const a = POR_TECLA[ev.code];
      if (a) agir(a, true);
    }
  }
  // controle: botões do mapa padrão, por posição
  const PARTES = { 0: "fb", 1: "fr", 2: "fl", 3: "ft", 4: "lb", 5: "rb", 6: "lt", 7: "rt", 8: "view", 9: "menu", 10: "ls", 11: "rs", 12: "up", 13: "down", 14: "left", 15: "right" };
  function pad(g) {
    if (!aberta || !el) return;
    const f = Disp.familia(g.id);
    if (modo === "controle" && f !== fam) { fam = f; desenhar(true); }
    const chave = (i) => `${g.index}:${i}`;
    for (const i in PARTES) {
      const on = !!(g.buttons[i] && g.buttons[i].pressed), antes = apertados.has(chave(i));
      if (on === antes) continue;
      on ? apertados.add(chave(i)) : apertados.delete(chave(i));
      if (on) toque();
      luz(`[data-p="${PARTES[i]}"]`, on);
      if (!on) continue;
      const n = Number(i);
      if (n === Disp.confirma(fam)) agir("ok", true);
      else if (n === Disp.volta(fam)) agir("voltar", true);
      else if (n === 12) agir("cima", true);
      else if (n === 13) agir("baixo", true);
      else if (n === 4) agir("lb", true);
      else if (n === 5) agir("rb", true);
    }
    // analógicos: o botão do desenho acompanha
    [["ls", 0, 1], ["rs", 2, 3]].forEach(([p, ax, ay]) => {
      const m = el.querySelector(`[data-p="${p}"] .mira`);
      if (m) m.style.transform = `translate(${((g.axes[ax] || 0) * 7).toFixed(1)}px, ${((g.axes[ay] || 0) * 7).toFixed(1)}px)`;
    });
    // segurar os dois botões do meio por 0,5 s: o anel enche e o menu abre ou fecha
    const dois = !!(g.buttons[8] && g.buttons[8].pressed && g.buttons[9] && g.buttons[9].pressed);
    if (dois && !seg.ativo && !seg.feito) { seg.ativo = true; seg.t0 = performance.now(); anel(); }
    if (!dois) { seg.ativo = false; seg.feito = false; pintaAnel(0); }
  }
  function anel() {
    cancelAnimationFrame(seg.raf);
    const passoAnel = () => {
      if (!seg.ativo || !aberta) return;
      const p = Math.min(1, (performance.now() - seg.t0) / 500);
      pintaAnel(p);
      if (p >= 1) { seg.ativo = false; seg.feito = true; agir("alternar", true); el.querySelector(".anel")?.classList.add("cheio"); dorme(() => el.querySelector(".anel")?.classList.remove("cheio"), 260); return; }
      seg.raf = requestAnimationFrame(passoAnel);
    };
    seg.raf = requestAnimationFrame(passoAnel);
  }
  function pintaAnel(p) {
    const c = el && el.querySelector(".enche");
    if (!c) return;
    c.style.strokeDashoffset = String(94.25 * (1 - p));
    el.querySelector(".anel").classList.toggle("on", p > 0);
  }

  // ------------------------------------------------------------ demonstração quando ninguém aperta
  // a pessoa apertou de verdade: a demonstração se cala e só volta depois de 6 s sem toque
  function toque() {
    ultimoToque = performance.now();
    limpa();
    el.querySelectorAll(".demo-on").forEach((x) => x.classList.remove("on", "demo-on"));
    if (!seg.ativo) pintaAnel(0);
    seguro = dorme(demo, 6000);
  }
  function parar() { limpa(); cancelAnimationFrame(seg.raf); if (el) { el.querySelectorAll(".k.on, .p.on").forEach((x) => x.classList.remove("on")); pintaAnel(0); } seg.ativo = false; }
  function demo() {
    if (!aberta || passo === 3 || rm() || document.hidden) return;
    const acende = (sel, on) => el.querySelectorAll(sel).forEach((x) => { x.classList.toggle("on", on); x.classList.toggle("demo-on", on); });
    const apertar = (sel, ms = 240) => { acende(sel, true); dorme(() => acende(sel, false), ms); };
    if (passo === 1) {
      const sel = modo === "teclado" ? '[data-code="F4"]' : '[data-p="view"], [data-p="menu"]';
      const rodada = () => {
        if (!aberta || passo !== 1) return;
        if (modo === "teclado") { apertar(sel, 600); dorme(() => agir("alternar"), 40); }
        else {
          acende(sel, true);
          for (let k = 1; k <= 10; k++) dorme(() => pintaAnel(k / 10), k * 50);
          dorme(() => { agir("alternar"); acende(sel, false); pintaAnel(0); }, 540);
        }
        dorme(rodada, 2700);
      };
      dorme(rodada, 900);
      return;
    }
    // passo 2: baixa, baixa, confirma, troca de aba, confirma de novo, volta
    const alvo = (a) => modo === "teclado"
      ? { cima: '[data-code="ArrowUp"]', baixo: '[data-code="ArrowDown"]', ok: '[data-code="Enter"]', lb: '[data-code="KeyQ"]', rb: '[data-code="KeyE"]' }[a]
      : { cima: '[data-p="up"]', baixo: '[data-p="down"]', ok: `[data-p="${Disp.confirma(fam) ? "fr" : "fb"}"]`, lb: '[data-p="lb"]', rb: '[data-p="rb"]' }[a];
    const roteiro = ["baixo", "baixo", "ok", "rb", "baixo", "ok", "lb", "cima"];
    let i = 0;
    const proximo = () => { if (!aberta || passo !== 2) return; const a = roteiro[i++ % roteiro.length]; apertar(alvo(a), 260); agir(a); dorme(proximo, 760); };
    dorme(proximo, 700);
  }

  // ------------------------------------------------------------ abrir, passos, fechar
  function ir(n) {
    n = Math.max(1, Math.min(3, n));
    if (n === passo) return;
    const antes = document.activeElement, corpo = $a("#aprTexto");
    passo = n;
    // o texto troca em duas pontas curtas (sai rápido, entra um pouco mais devagar); o desenho não pisca
    corpo.classList.add("troca");
    dorme(() => { desenhar(false); corpo.classList.remove("troca"); focoDoPasso(); }, rm() ? 0 : 110);
    $a("#aprFaca").classList.remove("fez");
    void antes;
  }
  const focoDoPasso = () => (passo === 2 ? $a("#aprTela") : $a("#aprProx")).focus({ preventScroll: true });
  function aparelhoInicial() {
    const pads = [...(navigator.getGamepads ? navigator.getGamepads() : [])].filter(Boolean);
    if (pads.length) { fam = Disp.familia(pads[0].id); return "controle"; }
    return "teclado";
  }
  function abrir(forcar) {
    if (aberta) return;
    if (!el) montar();
    passo = 1; linha = 0; aba = 0; lig.fill(false); menuAberto = true; apertados = new Set();
    seg = { t0: 0, ativo: false, feito: false, raf: 0 };
    const inicial = forcar && forcar.modo ? forcar.modo : aparelhoInicial();
    modo = inicial;
    if (forcar && forcar.fam) fam = forcar.fam;
    if (forcar && forcar.passo) passo = forcar.passo;
    pintaLinhas();
    aberta = true;
    desenhar(true);
    abrirPainel(el, passo === 2 ? $a("#aprTela") : $a("#aprProx"));
  }
  function fechar() {
    if (!aberta) return;
    fecharPainel();
  }
  function parou() {
    aberta = false;
    parar();
    api.invoke("menu_visto").catch(() => {});
    if (conf) conf.menu_visto = true;
  }
  // Esc e B: no passo 2 treinam o "voltar" do menu; nos outros fecham a apresentação
  const treinaVoltar = () => aberta && passo === 2;
  // um controle chegou ou saiu com a apresentação aberta: o desenho segue o aparelho
  function mudouAparelho() {
    if (!aberta) return;
    const novo = aparelhoInicial();
    if (novo !== modo || novo === "controle") { modo = novo; desenhar(true); }
  }

  const idioma = () => { if (aberta) desenhar(false); };
  const naZona = (e) => aberta && passo === 2 && e && e.id === "aprTela";
  return { naZona, idioma, abrir, fechar, tecla, pad, treinaVoltar, mudouAparelho, get aberta() { return aberta; }, get modo() { return modo; }, get fam() { return fam; } };
})();
