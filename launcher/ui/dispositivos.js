// Que controle é este? Uma resposta só, para o launcher inteiro (dicas, apresentação do menu, confirmar e voltar).
// Nomes e botões são os que a pessoa lê no controle dela; nenhum logo ou arte de fabricante.
"use strict";
const Disp = (() => {
  // ordem importa: 8BitDo e Switch antes do Xbox (o 8BitDo em modo XInput já se apresenta como Xbox: aí ele é Xbox mesmo)
  function familia(id) {
    const s = String(id || "").toLowerCase();
    if (/8bitdo|2dc8/.test(s)) return "8bitdo";
    if (/057e|pro controller|nintendo|switch/.test(s)) return "switch";
    if (/045e|xbox|xinput/.test(s)) return "xbox";
    if (/dualsense|0ce6|0df2/.test(s)) return "ps5";
    if (/054c|dualshock|playstation|^wireless controller/.test(s)) return "ps4";
    return "generico";
  }
  // grupo dos glifos: PlayStation usa formas; Switch troca A e B de lugar em relação ao Xbox
  const grupo = (f) => ({ ps: "ps", ps4: "ps", ps5: "ps", switch: "nintendo" }[f] || "xbox");
  // índice (mapa padrão do navegador) do botão que confirma e do que volta: no Switch o A fica à direita
  const confirma = (f) => (f === "switch" ? 1 : 0);
  const volta = (f) => (f === "switch" ? 0 : 1);
  const NOMES = {
    xbox: { combo: ["LB", "RB", "Menu"], ver: "View", ok: "A", voltar: "B", lb: "LB", rb: "RB" },
    ps4: { combo: ["L1", "R1", "Options"], ver: "Share", ok: "✕", voltar: "○", lb: "L1", rb: "R1" },
    ps5: { combo: ["L1", "R1", "Options"], ver: "Create", ok: "✕", voltar: "○", lb: "L1", rb: "R1" },
    switch: { combo: ["L", "R", "+"], ver: "−", ok: "A", voltar: "B", lb: "L", rb: "R" },
    "8bitdo": { combo: ["L1", "R1", "Start"], ver: "Select", ok: "A", voltar: "B", lb: "L1", rb: "R1" },
    generico: { combo: ["L1", "R1", "Start"], ver: "Select", ok: "A", voltar: "B", lb: "L1", rb: "R1" },
  };
  NOMES.ps = NOMES.ps4; // apelido usado nas telas de demonstração
  const nomes = (f) => NOMES[f] || NOMES.generico;
  const combo = (f) => nomes(f).combo.join(" + ");
  return { familia, grupo, confirma, volta, nomes, combo, TODAS: ["xbox", "ps4", "ps5", "switch", "8bitdo", "generico"] };
})();
