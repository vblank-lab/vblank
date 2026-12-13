// "Fale com a gente": a mensagem da pessoa, o código dela e as nossas respostas.
// O texto que chega do servidor entra sempre como texto (textContent), nunca como HTML.
"use strict";
const Suporte = (() => {
  const TIPOS = ["bom", "lento", "erro", "ideia"], VISTO = "vblank.suporte.visto", ESCREVEU = "vblank.suporte";
  const $s = (q) => document.querySelector(q);
  let tipo = null, junto = null, mensagens = [], mandando = false, recadoDe = null;

  const ultimaResposta = () => Math.max(0, ...mensagens.map((m) => m.respondida || 0));
  const temNova = () => ultimaResposta() > Number(localStorage.getItem(VISTO) || 0);

  async function ler() {
    if (!ajuda.disponivel || !localStorage.getItem(ESCREVEU)) return;
    try { mensagens = (await api.invoke("suporte_respostas")) || []; } catch (_) { return; } // sem internet: fica o que já tinha
    desenhar();
  }
  function desenhar() {
    const b = $s("#supBtn");
    b.hidden = !ajuda.disponivel;
    b.textContent = t(temNova() ? "sup.nova" : "sup.titulo");
    b.classList.toggle("tem", temNova());
    $s("#supTipos").replaceChildren(...TIPOS.map((id) => {
      const o = document.createElement("button");
      o.className = "f btn pers-op";
      o.dataset.id = id;
      o.setAttribute("role", "radio");
      o.setAttribute("aria-checked", String(tipo === id));
      o.textContent = t(`sup.${id}`);
      o.addEventListener("click", () => { tipo = id; $s("#supTipos").classList.remove("falta"); desenhar(); $s(`#supTipos [data-id="${id}"]`).focus({ preventScroll: true }); });
      return o;
    }));
    const j = $s("#supJunto"), on = junto ?? ajuda.resposta === true;
    $s("#supJuntoBox").hidden = !ajuda.partida;
    j.setAttribute("aria-checked", String(on));
    $s("#supPartida").textContent = ajuda.partida || "";
    pronto();
    const diz = $s("#supRecado");
    diz.textContent = recadoDe ? t(recadoDe[0], recadoDe[1]) : "";
    diz.className = `sup-recado ${recadoDe ? recadoDe[2] : ""}`;
    const data = (s) => new Date(s * 1000).toLocaleDateString(document.documentElement.lang);
    $s("#supSuas").hidden = !mensagens.length;
    $s("#supLista").replaceChildren(...mensagens.map((m) => {
      const li = document.createElement("li"), cab = document.createElement("p"), txt = document.createElement("p"), r = document.createElement("p");
      cab.className = "sup-cab"; cab.textContent = `${m.codigo} · ${data(m.em)}${TIPOS.includes(m.tipo) ? " · " + t(`sup.${m.tipo}`) : ""}`;
      txt.className = "sup-dito"; txt.textContent = m.texto;
      r.className = m.resposta ? "sup-resposta" : "sup-espera"; r.textContent = m.resposta || t("sup.espera");
      li.append(cab, txt, r);
      return li;
    }));
  }
  const texto = () => $s("#supTexto").value.trim();
  function pronto() {
    $s("#supConta").textContent = `${$s("#supTexto").value.length} / 1000`;
    $s("#supEnviar").setAttribute("aria-disabled", String(mandando || !tipo || texto().length < 3));
  }
  async function mandar() {
    if (mandando) return;
    if (!tipo) { $s("#supTipos").classList.add("falta"); return $s("#supTipos button").focus(); }
    if (texto().length < 3) return $s("#supTexto").focus();
    mandando = true; recadoDe = null; desenhar();
    try {
      const codigo = await api.invoke("suporte_enviar", { tipo, texto: texto(), junto: !!ajuda.partida && (junto ?? ajuda.resposta === true) });
      localStorage.setItem(ESCREVEU, "1");
      recadoDe = ["sup.recebido", { codigo }, "bom"];
      $s("#supTexto").value = ""; tipo = null;
      await ler();
    } catch (e) {
      recadoDe = [e && e.codigo === "muitas" ? "sup.muitas" : "sup.falhou", null, "ruim"]; // o que a pessoa escreveu continua ali
    }
    mandando = false; desenhar();
  }
  async function abrir() {
    recadoDe = null;
    await lerAjuda();
    desenhar();
    $s("#painelSup .det-corpo").scrollTop = 0;
    $s("#supTipos").classList.remove("falta");
    $s("#supSuas").classList.toggle("antes", temNova()); // resposta nova vem em cima
    abrirPainel($s("#painelSup"), temNova() ? $s("#fecharSup") : $s("#supTipos button"));
    await ler();
    localStorage.setItem(VISTO, String(ultimaResposta()));
  }
  function ligar() {
    $s("#supBtn").addEventListener("click", abrir);
    $s("#fecharSup").addEventListener("click", fecharPainel);
    $s("#painelSup").addEventListener("fechou", desenhar);
    $s("#supTexto").addEventListener("input", pronto);
    $s("#supJunto").addEventListener("click", () => { junto = !(junto ?? ajuda.resposta === true); desenhar(); });
    $s("#supVer").addEventListener("click", () => { const p = $s("#supPartida"); p.hidden = !p.hidden; $s("#supVer").setAttribute("aria-expanded", String(!p.hidden)); });
    $s("#supEnviar").addEventListener("click", mandar);
  }
  return { ligar, desenhar, ler };
})();
