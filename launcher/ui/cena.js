// vblank.lab — a cena de fundo: o sinal de vídeo vira uma cidade ao pôr do sol, desenhada só com código.
// A linha do horizonte é a onda quadrada do logo e também a barra de progresso (acende da esquerda para a direita).
// Um shader pequeno: 30 quadros por segundo quando algo muda, 12 no balanço da água e das nuvens, e nenhum
// depois de 20 s sem ninguém mexer, sem o foco da janela ou com o jogo aberto.
"use strict";
(function () {
  const VERT = "attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
  const FRAG = `
precision highp float;
uniform vec2 r; uniform float t, luz, prog, modo;
const float H = .42;
float h1(float n){ return fract(sin(n * 91.345) * 47453.545); }
float h2(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float ruido(vec2 p){
  vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(h2(i), h2(i + vec2(1, 0)), f.x), mix(h2(i + vec2(0, 1)), h2(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p){ float a = .5, s = 0.; for (int i = 0; i < 4; i++) { s += a * ruido(p); p = p * 2.03 + 17.7; a *= .5; } return s; }

vec3 degrade(float y){
  vec3 c = mix(vec3(1., .71, .39), vec3(1., .43, .22), smoothstep(0., .16, y));
  c = mix(c, vec3(.87, .25, .47), smoothstep(.12, .34, y));
  c = mix(c, vec3(.42, .16, .46), smoothstep(.30, .62, y));
  return mix(c, vec3(.13, .07, .20), smoothstep(.56, 1.05, y));
}
vec2 sol(float a){ return vec2(a * .735, H + mix(-.24, .15, luz)); }

vec3 ceu(vec2 q, float a, float reflexo){
  vec2 s = sol(a);
  float dx = abs(q.x - s.x), y = (q.y - H) / (1. - H);
  float yy = y + .62 * pow(dx / a, 1.35);
  vec3 noite = mix(vec3(.34, .13, .37), vec3(.09, .05, .15), smoothstep(-.05, .75, yy));
  float d = distance(q, s);
  vec3 c = mix(noite, degrade(yy), luz);
  c += vec3(1., .52, .26) * exp(-d * 5.2) * .42 * (.35 + .65 * luz);
  // o sol: creme em cima, laranja embaixo
  vec3 cs = mix(vec3(1., .47, .25), vec3(1., .90, .72), smoothstep(-.12, .10, q.y - s.y));
  cs = mix(cs, vec3(1., .52, .30), reflexo);
  float disco = (1. - smoothstep(.1310, .1335, d)) * smoothstep(0., .25, luz);
  c = mix(c, cs, disco * (1. - .45 * reflexo));
  // nuvens em camadas finas, acesas por baixo perto do sol
  float n = fbm(vec2(q.x * 1.5 + t * .0075, q.y * 10.5 - t * .0012));
  float m = smoothstep(.50, .74, n) * smoothstep(.02, .16, y) * (1. - smoothstep(.72, 1., y)) * (1. - .7 * reflexo);
  vec3 acesa = mix(vec3(.55, .20, .50), vec3(1., .58, .42), exp(-d * 2.6));
  vec3 cn = mix(vec3(.21, .10, .28), acesa, luz * (.45 + .55 * (1. - smoothstep(.52, .74, n))));
  cn = mix(cn, vec3(1., .60, .42), disco); // na frente do sol a nuvem fica quente, nunca cinza
  return mix(c, cn, m * mix(.62, .42, disco));
}

// a cidade é uma onda quadrada: patamares altos e baixos de largura variável
float alto(float x, float lado, float semente){
  float id = floor(x / lado), g = floor(id * .5 + h1(floor(id * .25) + semente) * .9);
  float v = h1(g * 1.7 + semente);
  return v < .30 ? 0. : .016 + .088 * h1(g * 3.1 + semente * 2.);
}
// mais baixa à esquerda, sob os títulos; o fator muda por quarteirão, para os telhados ficarem retos
float perto(float x, float a){ float q = (floor(x / .094) + .5) * .094; return alto(x, .0235, 4.) * mix(.42, 1., smoothstep(.16, .62, q / a)); }
float longe(float x, float a){ x += .011; float q = (floor(x / .124) + .5) * .124; return (alto(x, .031, 23.) * 1.35 + .012) * mix(.35, 1., smoothstep(.10, .70, q / a)); }

void main(){
  vec2 uv = gl_FragCoord.xy / r; float a = r.x / r.y; vec2 p = vec2(uv.x * a, uv.y);
  float px = 1. / r.y; vec3 c; vec3 fundo = vec3(.090, .051, .141);
  float aceso = modo < .5 ? luz : modo < 1.5 ? step(uv.x, prog) : 1. - smoothstep(.0, .16, abs(uv.x - (fract(t * .16) * 1.4 - .2)));
  if (p.y >= H) {
    c = ceu(p, a, 0.);
    float y = p.y - H;
    // fileira de trás, na névoa
    c = mix(c, mix(vec3(.20, .09, .27), vec3(.52, .19, .42), luz * .8), step(y, longe(p.x, a)) * .96);
    // fileira da frente
    float w = .0235, xl = floor(p.x / w) * w, xm = xl + w * .5, hc = perto(xm, a);
    vec3 predio = mix(vec3(.085, .045, .135), vec3(.125, .055, .175), luz);
    if (y < hc) {
      c = predio;
      vec2 g = vec2(p.x / .0047, y / .0078), gi = floor(g), gf = fract(g);
      float jan = step(.74, h2(gi + 3.)) * step(.28, gf.x) * step(gf.x, .78) * step(.30, gf.y) * step(gf.y, .74) * step(.010, hc - y) * step(.006, y);
      c = mix(c, vec3(1., .74, .42), jan * aceso * (.35 + .5 * h2(gi + 9.)));
    }
    // o contorno: um traço só, como o sinal na tela do osciloscópio
    float he = perto(xm - w, a), hd = perto(xm + w, a), dl = abs(y - hc);
    if (y < max(hc, he) && y > min(hc, he)) dl = min(dl, p.x - xl);
    if (y < max(hc, hd) && y > min(hc, hd)) dl = min(dl, xl + w - p.x);
    float esp = max(1.15 * px, .0013), traco = 1. - smoothstep(esp, esp + 1.2 * px, dl);
    vec3 apagado = mix(predio, vec3(.96, .93, .89), .26), vivo = modo < .5 ? vec3(1., .84, .66) : vec3(1., .42, .19);
    c = mix(c, mix(apagado, vivo, aceso), traco);
    if (modo > .5) c += vec3(1., .36, .14) * exp(-dl * 150.) * aceso * .42;
  } else {
    // a água: o céu de volta, quebrado em linhas horizontais
    float dy = H - p.y;
    float onda = (ruido(vec2(p.x * 5., dy * 85. - t * .22)) - .5) * (.012 + dy * .16);
    vec2 q = vec2(p.x + onda, H + dy * 1.18);
    c = ceu(q, a, 1.) * vec3(.56, .46, .54);
    float hr = max(perto(q.x, a), longe(q.x, a) * .8);
    c = mix(c, vec3(.11, .05, .16), (1. - smoothstep(hr - .012, hr + .012, dy)) * .85);
    // rastro do sol em traços
    vec2 s = sol(a);
    float lin = floor(dy * 118.), larg = .055 + dy * .34;
    float br = ruido(vec2(p.x * 15. + lin * 3.7, lin * 1.9 + t * .34));
    float tr = smoothstep(.52, .70, br) * (1. - smoothstep(larg * .25, larg, abs(p.x - s.x))) * step(.22, fract(dy * 118.));
    c = mix(c, vec3(1., .62, .36), tr * luz * .74 * exp(-dy * 3.4));
    if (modo > .5) c += vec3(1., .36, .14) * exp(-dy * 60.) * aceso * .30;
    // embaixo fica calmo, para o texto
    c = mix(c, fundo, smoothstep(.0, .36, dy) * .86 + (1. - smoothstep(.25, .75, uv.x)) * .10);
  }
  // penumbra à esquerda, onde moram os títulos
  c *= 1. - .34 * (1. - smoothstep(.0, .62, uv.x)) * smoothstep(H, H + .12, uv.y);
  c += (h2(gl_FragCoord.xy + fract(t)) - .5) / 110.; // sem faixas no degradê
  gl_FragColor = vec4(c, 1.);
}`;

  let perdeu = null; // WEBGL_lose_context enquanto o céu está solto
  let gl = null, tela = null, vivo = false, pedido = 0, ultimo = 0, relogio = 40;
  let mexida = 0, ritmo = 1; // ritmo: 1 = o céu anda; vai a 0 devagar quando ninguém mexe, para não congelar de repente
  const u = {};
  const alvo = { luz: 0, prog: 0, modo: 0 }, atual = { luz: 0, prog: 0, modo: 0 };

  function compilar(tipo, src) {
    const s = gl.createShader(tipo);
    gl.shaderSource(s, src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error("cena: " + gl.getShaderInfoLog(s));
    return s;
  }
  function montar() {
    const prog = gl.createProgram();
    gl.attachShader(prog, compilar(gl.VERTEX_SHADER, VERT));
    gl.attachShader(prog, compilar(gl.FRAGMENT_SHADER, FRAG));
    gl.linkProgram(prog); gl.useProgram(prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const p = gl.getAttribLocation(prog, "p");
    gl.enableVertexAttribArray(p); gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0);
    for (const n of ["r", "t", "luz", "prog", "modo"]) u[n] = gl.getUniformLocation(prog, n);
  }
  function medir() {
    const dpr = window.devicePixelRatio || 1, w = innerWidth * dpr, h = innerHeight * dpr;
    const k = Math.min(1, 2560 / w); // em 4K desenha em 1440p: não dá para notar e custa menos da metade
    tela.width = Math.max(1, Math.round(w * k)); tela.height = Math.max(1, Math.round(h * k));
  }
  function pintar() {
    if (!gl || gl.isContextLost()) return;
    gl.viewport(0, 0, tela.width, tela.height);
    gl.uniform2f(u.r, tela.width, tela.height); gl.uniform1f(u.t, relogio);
    gl.uniform1f(u.luz, atual.luz); gl.uniform1f(u.prog, atual.prog); gl.uniform1f(u.modo, atual.modo);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  const mudando = () => alvo.modo === 2 || alvo.modo !== atual.modo || Math.abs(alvo.luz - atual.luz) > .002 || Math.abs(alvo.prog - atual.prog) > .0005;
  // espera num timer e só então pede o quadro: pedir a cada atualização do monitor acordaria o navegador 144 vezes por segundo
  function agendar() {
    if (vivo && !pedido) pedido = setTimeout(() => { if (vivo) requestAnimationFrame(quadro); else pedido = 0; }, mudando() ? 24 : 76);
  }
  function quadro(agora) {
    pedido = 0;
    if (!vivo) return;
    const s = Math.min(Math.max(agora - ultimo, 0), 100) / 1000, quieto = alvo.modo !== 2 && agora - mexida > window.Cena.espera;
    ultimo = agora;
    ritmo += ((quieto ? 0 : 1) - ritmo) * (1 - Math.exp(-s * 1.5));
    relogio += s * ritmo;
    atual.modo = alvo.modo;
    atual.luz += (alvo.luz - atual.luz) * (1 - Math.exp(-s * 2.6));
    atual.prog += (alvo.prog - atual.prog) * (1 - Math.exp(-s * 7));
    pintar();
    window.Cena.quadros++;
    if (!quieto || ritmo > .03 || mudando()) agendar();
  }
  function mexeu() { mexida = performance.now(); acordar(); }
  function acordar() { if (vivo && !pedido) { ultimo = performance.now(); agendar(); } }
  for (const ev of ["pointermove", "pointerdown", "keydown", "wheel"]) addEventListener(ev, mexeu, { passive: true, capture: true });

  window.Cena = {
    espera: 20000, // ms sem ninguém mexer até o céu parar
    mexeu, // o controle não gera evento: quem lê o controle avisa
    quadros: 0, // quantos quadros a animação já desenhou (os testes conferem que ela para)
    iniciar(canvas) {
      tela = canvas;
      const op = { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: "low-power", preserveDrawingBuffer: false };
      try { gl = canvas.getContext("webgl", op); if (gl) montar(); } catch (e) { gl = null; console.warn(e); }
      if (!gl) { document.body.classList.add("sem-cena"); return false; }
      medir();
      addEventListener("resize", () => { if (!perdeu) { medir(); pintar(); } });
      canvas.addEventListener("webglcontextlost", (e) => e.preventDefault());
      canvas.addEventListener("webglcontextrestored", () => { montar(); medir(); pintar(); });
      pintar();
      return true;
    },
    // jogo na tela: devolve a memória da placa; volta igual com retomar()
    soltar() {
      if (!gl || perdeu || gl.isContextLost()) return;
      this.viver(false);
      perdeu = gl.getExtension("WEBGL_lose_context");
      if (perdeu) { perdeu.loseContext(); tela.width = tela.height = 1; }
    },
    retomar() { const p = perdeu; perdeu = null; if (p) p.restoreContext(); },
    // luz: 0 noite, 1 pôr do sol; prog: 0 a 1, null (sem barra) ou "indefinido"
    mostrar(luz, prog) {
      const modo = prog === null ? 0 : prog === "indefinido" ? 2 : 1;
      if (modo === 1 && alvo.modo !== 1) atual.prog = 0;
      alvo.luz = luz; alvo.modo = modo;
      if (modo === 1) alvo.prog = prog;
      if (vivo) { if (mudando()) acordar(); }
      else if (mudando()) { Object.assign(atual, alvo); pintar(); } // parada: um quadro só, já no valor final
    },
    viver(sim) {
      if (sim === vivo) return;
      vivo = sim;
      if (vivo) mexeu();
      else { clearTimeout(pedido); pedido = 0; Object.assign(atual, alvo); pintar(); }
    },
  };
})();
