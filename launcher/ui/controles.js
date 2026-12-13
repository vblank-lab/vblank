// Os botões do jogo: a página "Controles" e a dica que passa enquanto a pessoa espera. Uma lista só para as duas.
// Cada linha é o que se aperta no teclado e no controle; sem botão no controle, mostra a tecla.
"use strict";
const Controles = (() => {
  const LISTA = [
    { id: "mods", tec: ["F4"], pad: (n) => n.combo, segure: true, mods: true },
    { id: "ajustes", tec: ["F10"], pad: (n) => [n.ver, n.combo[2]] },
    { id: "abas", tec: ["Q", "E"], pad: (n) => [n.lb, n.rb], ou: true },
    { id: "fps", tec: ["F9"] },
    { id: "fg", tec: ["F11"] },
    { id: "pessoa", tec: ["F7"] },
    { id: "mouse", tec: ["F6"] },
  ];
  const TROCA = 7000; // ms de cada dica: dá para ler duas vezes
  let vez = 0, relogio = null;

  const noPad = () => entrada !== "mouse" && entrada !== "teclado";
  const visiveis = () => LISTA.filter((l) => !l.mods || (conf && conf.menu_mods));
  function teclas(l, pad) {
    const botoes = pad && l.pad ? l.pad(Disp.nomes(entrada)) : l.tec, caixa = document.createElement("span");
    caixa.className = "ctl-teclas";
    caixa.dir = "ltr";
    if (pad && l.pad && l.segure) { const s = document.createElement("small"); s.textContent = t("ctl.segure"); caixa.append(s); }
    botoes.forEach((b, i) => {
      if (i && !l.ou) caixa.append("+");
      const k = document.createElement("kbd");
      k.className = "tecla";
      k.textContent = b;
      caixa.append(k);
    });
    return caixa;
  }
  function linha(l, tag) {
    const e = document.createElement(tag), s = document.createElement("span");
    s.textContent = t(`ctl.${l.id}`);
    e.append(teclas(l, noPad()), s);
    return e;
  }
  function desenhar() {
    const lista = document.querySelector("#ctlLista");
    if (!lista) return;
    lista.replaceChildren(...visiveis().map((l) => linha(l, "li")));
    document.querySelector("#ctlTreinar").hidden = !(conf && conf.menu_mods);
    if (relogio) mostrar();
  }
  function mostrar() {
    const v = visiveis(), p = linha(v[vez % v.length], "p");
    document.querySelector("#dicaEspera").replaceChildren(p);
  }
  // liga e desliga com a tela de espera; a dica de agora continua a mesma se a tela só se redesenhou
  function espera(on) {
    const caixa = document.querySelector("#dicaBox");
    if (on === !!relogio) return;
    caixa.hidden = !on;
    clearInterval(relogio);
    relogio = null;
    if (!on) return;
    relogio = setInterval(() => {
      if (document.hidden) return;
      const p = document.querySelector("#dicaEspera p");
      p?.classList.add("sai");
      setTimeout(() => { if (relogio) { vez++; mostrar(); } }, 160);
    }, TROCA);
    mostrar();
  }
  return { desenhar, espera };
})();
