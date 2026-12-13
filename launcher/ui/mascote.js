// O mascote da vblank.lab: o robô. Esta é a versão mecânico (macacão, boné, cinto e ferramentas), que cuida das atualizações.
// Desenho e movimento só com código nosso. Nada de quadros prontos: cada junta é uma mola que persegue um alvo, e os braços
// são articulados (ombro, cotovelo, mão). Assim ele passa de uma ação para outra sem corte, em qualquer momento.
// Só há laço de quadros enquanto ele está na tela.
"use strict";
const Mascote = (() => {
  const CHAO = 350, OMBRO = [46, -110], OSSO = 39, PARAFUSO = [433, 262], LUGAR = 292, FORA = -130;
  const limite = (x, a, b) => Math.min(b, Math.max(a, x));
  const suave = (u) => { u = limite(u, 0, 1); return u * u * (3 - 2 * u); };
  let serie = 0;

  const roda = (r, dentes, furo) => { // engrenagem
    let d = "";
    for (let i = 0; i < dentes * 2; i++) {
      const a = (i / (dentes * 2)) * Math.PI * 2, b = ((i + 1) / (dentes * 2)) * Math.PI * 2, R = i % 2 ? r : r * 1.28, k = i % 2 ? 0 : .05;
      d += `${i ? "L" : "M"}${(Math.cos(a + k) * R).toFixed(1)} ${(Math.sin(a + k) * R).toFixed(1)}L${(Math.cos(b - k) * R).toFixed(1)} ${(Math.sin(b - k) * R).toFixed(1)}`;
    }
    return `<path d="${d}Z"/><circle r="${furo}" class="m-furo"/>`;
  };

  function desenho(u) {
    const mao = `<path class="m-luva" d="M-13 -5c0 -8 6 -13 13 -13s13 5 13 13v6c0 8 -6 14 -13 14s-13 -6 -13 -14z"/><path class="m-luva-s" d="M-12 2c2 12 21 13 25 -1v1c0 8 -6 13 -13 13s-12 -5 -12 -13z"/><path class="m-luva-d" d="M4.5 -16v10M-3.5 -15v8"/>`;
    return `<svg class="m-svg" viewBox="0 0 720 400" aria-hidden="true">
<defs>
  <linearGradient id="${u}c" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFF8EF"/><stop offset=".62" stop-color="#F4E6DC"/><stop offset="1" stop-color="#CDB3C0"/></linearGradient>
  <linearGradient id="${u}l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FF6A33"/><stop offset="1" stop-color="#E03E12"/></linearGradient>
  <linearGradient id="${u}t" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2C1846"/><stop offset="1" stop-color="#12091E"/></linearGradient>
  <linearGradient id="${u}q" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#6B4A8E"/><stop offset="1" stop-color="#3D2659"/></linearGradient>
  <linearGradient id="${u}a" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#E4F6FF"/><stop offset=".5" stop-color="#A9CFE2"/><stop offset="1" stop-color="#5F8CA8"/></linearGradient>
  <linearGradient id="${u}k" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#8460B4"/><stop offset="1" stop-color="#573884"/></linearGradient>
  <clipPath id="${u}r"><rect x="-48" y="-132" width="96" height="82" rx="28"/></clipPath><clipPath id="${u}h"><rect x="-65" y="-232" width="130" height="98" rx="34"/></clipPath>
  <radialGradient id="${u}s"><stop offset="0" stop-color="#05020A" stop-opacity=".6"/><stop offset="1" stop-color="#05020A" stop-opacity="0"/></radialGradient>
  <clipPath id="${u}v"><rect x="409" y="208" width="54" height="104" rx="12"/></clipPath>
</defs>
<ellipse cx="540" cy="${CHAO + 3}" rx="165" ry="11" fill="url(#${u}s)"/>
<ellipse data-m="sombra" cx="0" cy="${CHAO + 3}" rx="74" ry="9" fill="url(#${u}s)"/>

<g data-m="maquina">
  <path class="m-cabo" d="M648 318C690 318 672 349 712 349"/>
  <rect x="396" y="${CHAO - 10}" width="34" height="12" rx="5" class="m-escuro"/><rect x="616" y="${CHAO - 10}" width="34" height="12" rx="5" class="m-escuro"/>
  <rect x="384" y="176" width="280" height="166" rx="30" fill="url(#${u}q)"/>
  <path class="m-brilho" d="M414 180h220c12 0 22 8 25 18"/>
  <rect x="384" y="320" width="280" height="22" rx="11" class="m-faixa"/>
  <rect x="409" y="208" width="54" height="104" rx="12" class="m-escuro"/>
  <g clip-path="url(#${u}v)"><g transform="translate(449 226)"><g data-m="roda2" class="m-roda b">${roda(17, 8, 6)}</g></g><g transform="translate(433 290)"><g data-m="roda3" class="m-roda c">${roda(15, 7, 5)}</g></g></g>
  <g transform="translate(${PARAFUSO})"><g data-m="roda1" class="m-roda">${roda(19, 9, 12)}</g><g data-m="parafuso"><path class="m-parafuso" d="M-9 0L-4.5 -7.8H4.5L9 0L4.5 7.8H-4.5Z"/><circle r="2.6" class="m-escuro"/></g></g>
  <g data-m="tampa"><rect x="407" y="206" width="58" height="108" rx="13" class="m-tampa"/><path class="m-dobra" d="M420 232h32M420 244h32M420 256h32"/><circle cx="416" cy="215" r="2.4" class="m-escuro"/><circle cx="456" cy="215" r="2.4" class="m-escuro"/><circle cx="416" cy="305" r="2.4" class="m-escuro"/><circle cx="456" cy="305" r="2.4" class="m-escuro"/></g>
  <rect x="480" y="202" width="162" height="106" rx="20" class="m-moldura"/>
  <rect x="488" y="210" width="146" height="90" rx="14" fill="url(#${u}t)"/>
  <path class="m-onda fundo" d="M504 282H522V264H548V282H560M594 282H618"/><rect x="567" y="276" width="20" height="8" class="m-onda-b fundo"/>
  <path class="m-onda cheia" data-m="onda" pathLength="100" d="M504 282H522V264H548V282H618"/>
  <text data-m="pct" x="561" y="250" class="m-pct">0%</text>
  <path data-m="certo" class="m-certo" d="M541 253l14 14 27 -31"/>
  <path class="m-vidro" d="M500 214h40l-30 82h-8c-8 0 -10 -4 -10 -10v-62c0 -6 3 -10 8 -10z"/>
  <g class="m-luzes"><circle cx="590" cy="331" r="4.4"/><circle cx="606" cy="331" r="4.4"/><circle cx="622" cy="331" r="4.4"/></g>
</g>

<g data-m="robo">
  <g data-m="bracoE"><path data-m="bordaE" class="m-borda"/><path data-m="tuboE" class="m-tubo tras"/><path data-m="mangaE" class="m-manga tras"/><circle data-m="cotoE" r="6.2" class="m-coto tras"/><g data-m="maoE" class="m-mao">${mao}</g></g>
  <path data-m="pernaE" class="m-perna tras"/><path data-m="pernaD" class="m-perna"/>
  <g data-m="botaE"><path class="m-bota" d="M-12 -15h20c10 3 17 8 17 15h-37z"/><path class="m-sola" d="M-13 -3h39v4h-39z"/></g>
  <g data-m="botaD"><path class="m-bota" d="M-12 -15h20c10 3 17 8 17 15h-37z"/><path class="m-sola" d="M-13 -3h39v4h-39z"/></g>
  <g data-m="tronco">
    <rect x="-48" y="-132" width="96" height="82" rx="28" fill="url(#${u}k)"/>
    <path fill="url(#${u}l)" d="M-48 -92c10 5 18 6 22 -2l4 -18c1 -5 4 -7 8 -7h28c4 0 7 2 8 7l4 18c4 8 12 7 22 2v22c0 14 -10 24 -24 24h-48c-14 0 -24 -10 -24 -24z"/>
    <path class="m-alca" d="M-18 -114L-30 -131M18 -114L30 -131"/><circle cx="-17" cy="-112" r="4.2" class="m-ouro"/><circle cx="17" cy="-112" r="4.2" class="m-ouro"/>
    <path class="m-costura" d="M-15 -101h30v14c0 6 -4 9 -9 9h-12c-5 0 -9 -3 -9 -9z"/>
    <path class="m-bolso" d="M-10 -86h5v-8h7v8h3"/><rect x="6.4" y="-88" width="5" height="3" class="m-ouro"/>
    <path class="m-sombra" clip-path="url(#${u}r)" d="M24 -134h30v90h-44c22 -20 24 -56 14 -90z"/><ellipse cx="2" cy="-131" rx="42" ry="9" class="m-sombra m-funda" clip-path="url(#${u}r)"/>
    <path class="m-cinto" d="M-47 -69c30 8 64 8 94 0v10c-30 8 -64 8 -94 0z"/><rect x="-9" y="-66" width="18" height="12" rx="3" class="m-ouro"/>
    <g class="m-chavinha"><path class="m-acab" d="M-36 -76v22" /><path class="m-cabo-p" d="M-36 -78v-10"/></g>
    <rect x="-42" y="-62" width="13" height="17" rx="4" class="m-couro"/><rect x="27" y="-62" width="16" height="18" rx="4" class="m-couro"/>
  </g>
  <g data-m="cabeca">
    <path class="m-pescoco" d="M-11 -126h22v-14h-22z"/>
    <g data-m="antena"><path class="m-haste" d="M-58 -206C-64 -222 -64 -228 -60 -238"/><rect data-m="luz" x="-67" y="-250" width="15" height="13" rx="3.5" class="m-luz"/></g>
    <rect x="-73" y="-200" width="14" height="34" rx="7" class="m-orelha"/><rect x="59" y="-200" width="14" height="34" rx="7" class="m-orelha"/>
    <rect x="-65" y="-232" width="130" height="98" rx="34" fill="url(#${u}c)"/>
    <path class="m-sombra" clip-path="url(#${u}h)" d="M44 -236h30v110h-120c60 2 92 -30 90 -110z"/><rect x="-54.5" y="-214.5" width="109" height="71" rx="24" class="m-aro"/><rect x="-52" y="-212" width="104" height="66" rx="22" fill="url(#${u}t)"/>
    <g data-m="rosto">
      <g data-m="olhos"><rect x="-27" y="-197" width="13" height="23" rx="6.5" class="m-olho"/><rect x="14" y="-197" width="13" height="23" rx="6.5" class="m-olho"/></g>
      <path data-m="alegre" class="m-olho-a" d="M-29 -181c2 -12 14 -12 16 0M13 -181c2 -12 14 -12 16 0"/>
      <path data-m="bocaO" class="m-boca" d="M-15 -166h7v8h14v-8h9"/>
      <path data-m="bocaR" class="m-boca" d="M-13 -166c5 10 21 10 26 0"/>
      <ellipse cx="-34" cy="-166" rx="6" ry="3.4" class="m-bochecha"/><ellipse cx="34" cy="-166" rx="6" ry="3.4" class="m-bochecha"/>
    </g>
    <path class="m-vidro" d="M-40 -208h26l-20 56h-4c-6 -2 -10 -8 -10 -15v-24c0 -8 3 -14 8 -17z"/>
    <path class="m-sombra m-funda" clip-path="url(#${u}h)" d="M-66 -212c36 -13 96 -13 132 0v9c-38 -11 -94 -11 -132 0z"/><g data-m="bone"><path fill="url(#${u}l)" d="M-62 -212c-2 -30 20 -46 62 -46s64 16 62 46c-40 -9 -84 -9 -124 0z"/><path class="m-aba" d="M-46 -217c28 -12 64 -12 92 0c9 4 10 13 2 14c-30 -8 -66 -8 -96 0c-8 -1 -7 -10 2 -14z"/><path class="m-sombra" d="M30 -251c24 8 34 20 32 39c-8 -2 -14 -3 -20 -4c2 -14 -2 -26 -12 -35z"/><path class="m-brilho" d="M-46 -236c6 -8 14 -12 24 -14"/><path class="m-bone-o" d="M-13 -231h7v-10h12v10h7"/><circle cy="-258" r="4.4" class="m-aba"/></g>
  </g>
  <g data-m="bracoD"><path data-m="somD" class="m-som" clip-path="url(#${u}r)"/><path data-m="bordaD" class="m-borda"/><path data-m="tuboD" class="m-tubo"/><path data-m="luzD" class="m-tubo-l"/><path data-m="mangaD" class="m-manga"/><circle data-m="cotoD" r="6.2" class="m-coto"/><g data-m="maoD" class="m-mao">
    <g data-m="chave"><path class="m-metal" fill="url(#${u}a)" d="M-20 -5.5H30C33 -14 41 -18 51 -16L44 -7.5V4.5L52 11C42 15 33 12 30 5.5H-20C-27 5.5 -27 -5.5 -20 -5.5Z"/><rect x="-24" y="-6.5" width="22" height="13" rx="5" class="m-pega"/><path class="m-luz-aco" d="M8 -2.4H30"/></g>
    <g data-m="martelo"><path class="m-cabo-b" d="M-16 0H40"/><path class="m-cabo-f" d="M-16 0H40"/><path class="m-cabo-p" d="M-17 0H-2"/><path class="m-metal" fill="url(#${u}a)" d="M34 -19h18c3 0 4 2 4 4v30c0 3 -1 4 -4 4h-18c-3 0 -4 -1 -4 -4v-30c0 -2 1 -4 4 -4z"/><path class="m-luz-aco" d="M36 -13h14"/></g>${mao}</g></g>
</g>
<g data-m="faiscas">${Array(14).fill('<path class="m-faisca" d="M0 0H9"/>').join("")}</g>
</svg>`;
  }

  // ------------------------------------------------------------ o robô vivo dentro de uma caixa
  function criar(caixa) {
    const palco = document.createElement("div"), balao = document.createElement("p");
    palco.className = "mascote"; balao.className = "m-balao"; balao.setAttribute("role", "status");
    palco.innerHTML = desenho(`mz${++serie}`);
    palco.append(balao); caixa.append(palco);
    const p = {}; palco.querySelectorAll("[data-m]").forEach((e) => (p[e.dataset.m] = e));
    const fagulhas = [...p.faiscas.children].map((el) => ({ el, vida: 0 }));
    const parado_ = matchMedia("(prefers-reduced-motion: reduce)").matches;

    // molas: [valor, velocidade, alvo, rigidez, amortecimento]
    const m = {};
    const mola = (n, v, k = 130, c = 19) => (m[n] = { x: v, v: 0, a: v, k, c });
    mola("corpoY", 0, 190, 17); mola("inclina", 0, 110, 16); mola("achata", 0, 320, 17);
    mola("cabR", 0, 95, 14); mola("cabY", 0, 170, 18); mola("olhaX", 0, 130, 20); mola("olhaY", 0, 130, 20);
    mola("olho", 1, 900, 55); mola("alegre", 0, 260, 30); mola("fala", 0, 260, 30);
    mola("dx", 62, 210, 23); mola("dy", -50, 210, 23); mola("dr", 60, 210, 23);
    mola("ex", -62, 170, 20); mola("ey", -50, 170, 20); mola("er", 0, 170, 18);
    mola("chave", 1, 240, 28); mola("martelo", 0, 240, 28); mola("antena", 0, 120, 7);
    mola("mqX", 0, 620, 20); mola("mqY", 0, 620, 20); mola("tampa", 0, 90, 17); mola("pct", 0, 620, 50);

    let estado = "fora", t0 = 0, rx = FORA, passeio = null, fase = 0, vx = 0, agora = 0, ultimo = 0, pedido = 0, morto = false;
    let piscar = 1400, falando = false, golpe = -1, giro = 0, girParafuso = 0, velRoda = 0, meta = 0, escrito = -1, feito = false, passoDt = .2;
    const dorme = (ms) => new Promise((r) => setTimeout(r, parado_ ? Math.min(ms, 700) : ms));

    function faiscar(x, y, n, forca = 1) {
      for (const f of fagulhas) {
        if (!n) break;
        if (f.vida > 0) continue;
        const a = -Math.PI / 2 + (Math.random() - .62) * 2.5, v = (120 + Math.random() * 190) * forca;
        Object.assign(f, { x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v, vida: 1, dura: .28 + Math.random() * .26 });
        n--;
      }
    }

    // os alvos de cada ação, em função do tempo dela. Coordenadas do robô: 0,0 é o chão entre os pés.
    function pensar(t, dt) {
      const A = (n, v) => (m[n].a = v), respira = Math.sin(agora * 2.3);
      let rumo = 0, alto = 0;
      A("corpoY", respira * 1.2); A("inclina", 0); A("cabR", respira * .8); A("cabY", respira * 1.1); A("olhaX", 0); A("olhaY", 0);
      A("alegre", 0); A("chave", 1); A("martelo", 0); A("achata", 0); A("er", 0);
      A("dx", 66); A("dy", -56 + respira); A("dr", 62); A("ex", -64); A("ey", -54 + respira);
      for (const n of ["dx", "dy", "dr"]) { m[n].k = 210; m[n].c = 23; }

      if (estado === "anda") {
        const b = Math.sin(fase);
        rumo = Math.sign(vx);
        A("olhaX", rumo * 13); A("inclina", rumo * 5); A("cabR", rumo * 2 + Math.sin(fase * 2) * 1.6);
        A("ex", -56 + b * 24 * rumo); A("ey", -62 - Math.abs(b) * 5); A("dx", 60 - b * 18 * rumo); A("dy", -62); A("dr", 42);
      } else if (estado === "ola" || estado === "tchau") {
        const s = Math.sin(t * 10.5);
        A("ex", -112 + s * 10); A("ey", -160 - s * 13); A("er", s * 22);
        A("alegre", 1); A("cabR", -4 + Math.sin(t * 5.2) * 3); A("inclina", -2.5); A("olhaX", -2); A("cabY", -2);
        A("corpoY", Math.sin(t * 5.2) * 1.6);
      } else if (estado === "trabalha") {
        const c = t % 8.4;
        A("olhaX", 13); A("ex", -58); A("ey", -62);
        if (c < 3.6) { // aperta o parafuso com a chave: puxa forte, volta leve
          const u = (c % .9) / .9, puxa = u < .46, e = puxa ? suave(u / .46) : 1 - suave((u - .46) / .54), ang = -34 + e * 66, r = ang * Math.PI / 180;
          const px = PARAFUSO[0] - rx, py = PARAFUSO[1] - CHAO;
          A("dx", px - Math.cos(r) * 43); A("dy", py - Math.sin(r) * 43); A("dr", ang);
          for (const n of ["dx", "dy", "dr"]) { m[n].k = 620; m[n].c = 44; }
          if (puxa && c > .25) girParafuso += dt * 175 * Math.sin(Math.PI * u / .46);
          A("inclina", 5 + e * 4); A("olhaY", 5); A("cabR", 3 + e * 3); A("corpoY", 4 - e * 3);
          const g = Math.floor(c / .9) + (puxa ? 0 : .5);
          if (!puxa && g !== golpe) { golpe = g; faiscar(...PARAFUSO, 3, .7); m.mqX.v += 26; m.antena.v += 60; }
        } else if (c < 6.4) { // martela o canto da máquina: arma devagar, bate seco
          const d = c - 3.6, u = (d % .93) / .93, n = Math.floor(d / .93);
          A("chave", 0); A("martelo", 1);
          const arma = u < .6, e = arma ? suave(u / .6) : 1 - limite((u - .6) / .09, 0, 1);
          A("dx", 66 - e * 10); A("dy", -137 - e * 52); A("dr", 12 - e * 98);
          for (const q of ["dx", "dy", "dr"]) { m[q].k = arma ? 240 : 1500; m[q].c = arma ? 26 : 62; }
          A("inclina", 7 - e * 13); A("olhaY", -1 - e * 3); A("cabR", 4 - e * 9); A("cabY", e * -2);
          if (u > .72 && golpe !== 100 + n) { golpe = 100 + n; faiscar(400, 188, 6); m.mqY.v += 130; m.mqX.v += 70; m.achata.v += 2.6; m.antena.v -= 190; m.olho.x = .25; }
        } else { // confere o resultado: passa a mão na testa, olha a tela, faz que sim
          const d = c - 6.4;
          if (d < .95) { A("dx", 40 - d * 22); A("dy", -214); A("dr", -50); A("olhaY", 2); A("cabR", -5); A("chave", .0); A("alegre", 1); }
          else { A("olhaX", 14); A("olhaY", -4); A("cabR", 4); A("cabY", Math.sin((d - .95) * 14) * 4); A("ex", -42); A("ey", -70); A("alegre", 1); }
        }
      } else if (estado === "feliz") {
        const u = (t % .52) / .52, n = Math.floor(t / .52);
        alto = n < 2 ? 4 * 27 * u * (1 - u) : 0;
        A("alegre", 1); A("ex", -108); A("ey", -158 - (n < 2 ? 14 : 0)); A("dx", 106); A("dy", -160 - (n < 2 ? 14 : 0)); A("dr", -64); A("er", Math.sin(t * 13) * 14); A("cabR", Math.sin(t * 11) * 5);
        if (n < 3 && golpe !== 200 + n && u < .2) { golpe = 200 + n; m.achata.v += 3.4; m.antena.v += 160; if (n) faiscar(433, 190, 5, 1.1); }
      } else if (estado === "triste") {
        A("olhaX", 4); A("olhaY", 9); A("cabR", 9); A("cabY", 7); A("inclina", 3); A("corpoY", 4); A("dx", 54); A("dy", -44); A("dr", 84); A("ex", -52); A("ey", -44); m.olho.a = .55;
      }
      return alto;
    }

    // ombro → cotovelo → mão, dois ossos iguais. `dobra` diz para que lado o cotovelo aponta: mão baixa, para fora;
    // mão à frente ou no alto, para baixo e para fora. A troca gira pelo meio, como um braço visto de lado.
    const dobra = [-1, -1];
    function tubo(lado, hx, hy, dt) {
      const ox = OMBRO[0], oy = OMBRO[1], x = hx * lado, d0 = Math.hypot(x - ox, hy - oy) || 1, d = Math.min(d0, OSSO * 1.985);
      const ux = (x - ox) / d0, uy = (hy - oy) / d0, quer = Math.atan2(uy, ux) > .8 || ux < -.35 && uy > -.2 ? -1 : 1, q = lado > 0 ? 1 : 0;
      dobra[q] += (quer - dobra[q]) * Math.min(1, dt * 15);
      const h = Math.sqrt(Math.max(0, OSSO * OSSO - d * d / 4)) * dobra[q];
      const ex = (ox + ux * d / 2 - uy * h) * lado, ey = oy + uy * d / 2 + ux * h, mx = (ox + ux * d) * lado, my = oy + uy * d, sx = ox * lado;
      const n = (v) => v.toFixed(1);
      return { d: `M${n(sx)} ${oy}L${n(ex)} ${n(ey)}L${n(mx)} ${n(my)}`, manga: `M${n(sx)} ${oy}L${n(sx + (ex - sx) * .5)} ${n(oy + (ey - oy) * .5)}`, ex, ey, mx, my };
    }
    function vestir(n, b) {
      for (const k of ["borda", "tubo", "luz", "som"]) if (p[k + n]) p[k + n].setAttribute("d", b.d);
      p["manga" + n].setAttribute("d", b.manga);
      p["coto" + n].setAttribute("cx", b.ex.toFixed(1)); p["coto" + n].setAttribute("cy", b.ey.toFixed(1));
    }
    const T = (el, v) => el.setAttribute("transform", v), f = (x) => x.toFixed(2);

    function pintar(alto) {
      const andando = limite(Math.abs(vx) / 190, 0, 1), dir = Math.sign(vx) || 1, quica = Math.abs(Math.sin(fase)) * 6 * andando;
      const y = m.corpoY.x - quica, sq = limite(m.achata.x, -.14, .14);
      T(p.robo, `translate(${f(rx)} ${f(CHAO - alto)})`);
      p.sombra.setAttribute("cx", f(rx)); p.sombra.setAttribute("rx", f(74 - alto * .9));
      // pernas: o pé que avança sai do chão; o outro empurra
      [["E", -1, 0], ["D", 1, Math.PI]].forEach(([n, l, o]) => {
        const px = l * 21 + Math.sin(fase + o) * 25 * andando * dir, py = -Math.max(0, Math.cos(fase + o)) * 17 * andando - (alto > 2 ? 5 : 0), qx = l * 19, qy = -58 + y;
        p["perna" + n].setAttribute("d", `M${f(qx)} ${f(qy)}Q${f((qx + px) / 2 + dir * 7 * andando + l * Math.max(0, y) * 1.2)} ${f((qy + py - 13) / 2)} ${f(px - 2)} ${f(py - 13)}`);
        T(p["bota" + n], `translate(${f(px)} ${f(py)}) rotate(${f(-Math.max(0, Math.cos(fase + o + .8)) * 16 * andando * dir + (alto > 2 ? 14 : 0))}) scale(${dir < 0 && andando > .05 ? -1 : 1} 1)`);
      });
      const corpo = `translate(0 ${f(y)}) rotate(${f(m.inclina.x)} 0 -56)`;
      T(p.tronco, `${corpo} translate(0 -56) scale(${f(1 + sq)} ${f(1 - sq)}) translate(0 56)`);
      T(p.cabeca, `${corpo} translate(0 ${f(m.cabY.x + sq * 60)}) rotate(${f(m.cabR.x)} 0 -134)`);
      const lx = m.olhaX.x, ly = m.olhaY.x;
      T(p.rosto, `translate(${f(lx)} ${f(ly)})`); T(p.bone, `translate(${f(lx * .22)} ${f(ly * .2)})`);
      T(p.antena, `rotate(${f(limite(m.antena.x, -26, 26) - vx * .05)} -58 -204)`);
      const al = limite(m.alegre.x, 0, 1), fl = limite(m.fala.x, 0, 1);
      T(p.olhos, `translate(0 -185.5) scale(1 ${f(Math.max(.07, m.olho.x))}) translate(0 185.5)`);
      p.olhos.style.opacity = f(1 - al); p.alegre.style.opacity = f(al);
      const abre = falando ? .55 + .75 * Math.abs(Math.sin(agora * 11) * Math.sin(agora * 4.3 + 1)) : 1;
      p.bocaO.style.opacity = f(Math.max(1 - al, fl)); p.bocaR.style.opacity = f(Math.min(al, 1 - fl));
      T(p.bocaO, `translate(0 -162) scale(1 ${f(abre)}) translate(0 162)`);
      // braços: presos ao tronco (mesma inclinação), mãos no alvo
      const E = tubo(-1, m.ex.x, m.ey.x, passoDt), D = tubo(1, m.dx.x, m.dy.x, passoDt);
      const bx = `translate(0 ${f(y)})`;
      T(p.bracoE, bx); T(p.bracoD, bx);
      vestir("E", E); vestir("D", D);
      T(p.maoE, `translate(${f(E.mx)} ${f(E.my)}) rotate(${f(m.er.x)})`); T(p.maoD, `translate(${f(D.mx)} ${f(D.my)}) rotate(${f(m.dr.x)})`);
      for (const n of ["chave", "martelo"]) { const v = limite(m[n].x, 0, 1); p[n].style.opacity = f(v); T(p[n], `scale(${f(.7 + .3 * v)})`); }
      // máquina
      T(p.maquina, `translate(${f(m.mqX.x)} ${f(m.mqY.x)})`);
      T(p.roda1, `rotate(${f(giro)})`); T(p.roda2, `rotate(${f(-giro * 1.12 + 11)})`); T(p.roda3, `rotate(${f(-giro * 1.27 + 4)})`); T(p.parafuso, `rotate(${f(girParafuso)})`);
      const tp = m.tampa.x;
      p.tampa.style.opacity = f(limite(tp * 2.4, 0, 1)); T(p.tampa, `translate(${f((1 - tp) * -16)} ${f((1 - tp) * 34)}) rotate(${f((1 - tp) * -13)} 436 260)`);
      const n = Math.round(limite(m.pct.x, 0, 100));
      if (n !== escrito) { escrito = n; p.pct.textContent = `${n}%`; p.onda.style.strokeDashoffset = String(100 - n); }
      for (const q of fagulhas) {
        q.el.style.opacity = q.vida > 0 ? f(Math.min(1, q.vida * 1.7)) : "0";
        if (q.vida > 0) T(q.el, `translate(${f(q.x)} ${f(q.y)}) rotate(${f(Math.atan2(q.vy, q.vx) * 57.3)}) scale(${f(.4 + q.vida * .8)} 1)`);
      }
    }

    function avancar(dt) {
      agora += dt; passoDt = dt;
      const t = agora - t0;
      if (passeio) {
        const u = limite((agora - passeio.em) / passeio.dura, 0, 1), antes = rx;
        // sai de mansinho, anda firme, freia: o corpo acompanha a velocidade de verdade
        const e = u < .18 ? u * u / (.18 * 2 * .82) : u > .82 - .0001 && passeio.freia ? 1 - (1 - u) * (1 - u) / (.18 * 2 * .82) : (u - .09) / .82;
        rx = passeio.de + (passeio.ate - passeio.de) * (passeio.freia ? e : u < .18 ? e : (u - .09) / .91);
        vx = (rx - antes) / dt; fase += Math.abs(vx) * dt / 25;
        if (u >= 1) { const ok = passeio.ok; passeio = null; rx = Math.round(rx); ok(); }
      } else { vx *= Math.exp(-dt * 16); if (Math.abs(vx) < 2) vx = 0; }
      const alto = pensar(t, dt);
      piscar -= dt * 1000;
      if (estado !== "triste") m.olho.a = piscar < 0 ? .06 : 1;
      if (piscar < -95) piscar = 1700 + Math.random() * 2600;
      m.fala.a = falando ? 1 : 0; m.tampa.a = feito ? 1 : 0; m.pct.a = meta;
      velRoda += ((estado === "trabalha" ? 95 : feito ? 0 : 22) - velRoda) * Math.min(1, dt * 3); giro += velRoda * dt;
      const sub = Math.max(1, Math.ceil(dt / .006)), h = dt / sub;
      for (const k in m) { const q = m[k]; for (let i = 0; i < sub; i++) { q.v += ((q.a - q.x) * q.k - q.v * q.c) * h; q.x += q.v * h; } }
      for (const q of fagulhas) if (q.vida > 0) { q.vida -= dt / q.dura; q.vy += 620 * dt; q.x += q.vx * dt; q.y += q.vy * dt; }
      return alto;
    }
    function quadro(ms) {
      pedido = 0;
      if (morto) return;
      const dt = limite((ms - ultimo) / 1000, .001, .05); ultimo = ms;
      pintar(avancar(dt));
      pedido = requestAnimationFrame(quadro);
    }
    function mudar(e) { estado = e; t0 = agora; golpe = -1; if (parado_) { for (let i = 0; i < 90; i++) avancar(1 / 60); pintar(0); } }
    function andar(ate, dura, freia) {
      if (parado_) { rx = ate; mudar("parado"); return Promise.resolve(); }
      mudar("anda");
      return new Promise((ok) => (passeio = { de: rx, ate, dura, em: agora, freia, ok }));
    }
    function dizer(txt) {
      falando = !!txt;
      if (txt) balao.textContent = txt;
      balao.classList.toggle("on", !!txt);
    }
    pintar(0);
    if (!parado_) { ultimo = performance.now(); pedido = requestAnimationFrame(quadro); }

    return {
      palco,
      pronta() { feito = true; meta = 100; m.tampa.x = 1; m.pct.x = 100; palco.classList.add("feito"); }, // a máquina já consertada, desde o começo
      progresso(v) { meta = limite(v, 0, 100); if (parado_) { m.pct.x = meta; pintar(0); } },
      async chegar(fala) {
        palco.classList.add("on");
        await andar(LUGAR, 1.55, true);
        mudar("ola"); dizer(fala);
        await dorme(2300);
        dizer(""); falando = false;
      },
      trabalhar() { feito = false; mudar("trabalha"); },
      async comemorar() { meta = 100; feito = true; palco.classList.add("feito"); mudar("feliz"); await dorme(1350); },
      async tchau(fala) {
        mudar("tchau"); dizer(fala);
        await dorme(1900);
        dizer("");
        await andar(FORA, 1.35, false);
      },
      async lamentar() { mudar("triste"); await dorme(1300); },
      async sair() { palco.classList.remove("on"); await dorme(260); this.fim(); },
      fim() { if (morto) return; morto = true; cancelAnimationFrame(pedido); palco.remove(); },
      // para os testes: anda o relógio na mão e devolve o estado
      teste: { avancar: (s, passo = 1 / 60) => { for (let x = 0; x < s; x += passo) pintar(avancar(passo)); }, mudar, get estado() { return estado; }, parar() { cancelAnimationFrame(pedido); pedido = 0; morto = true; }, por(x) { rx = x; vx = 0; passeio = null; }, molas: m },
    };
  }
  return { criar };
})();
