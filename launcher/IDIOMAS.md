# Idiomas do launcher e do menu (documento interno)

- Fonte única: `ui/idiomas.json` (lista, nome na própria língua, direita-para-esquerda, locales do Windows) e `ui/i18n/<codigo>.json` (textos). O núcleo (`core/src/idioma.rs`) lê o mesmo `idiomas.json`.
- 44 idiomas. Detecta o idioma do Windows na primeira abertura; troca a qualquer hora pela lista (nome de cada um na própria língua).
- ar, he, fa espelham a tela inteira (`dir="rtl"`, propriedades lógicas no CSS).
- Fontes: só as do Windows (Segoe UI, Leelawadee UI, Nirmala UI, Microsoft JhengHei UI...); nada embutido.
- Tradução própria, **não revisada por falante nativo** em nenhum idioma além de pt-BR (aviso só aqui, nunca na tela).
- Termos que não se traduzem: ver `tools/validar-idiomas.mjs` (lista INTOCAVEIS).
- Conferir: `node tools/validar-idiomas.mjs` (chaves, marcadores, glossário), `cargo test -p vblank-core` (inclui o aviso do WebView2 em `idiomas.json`; se falhar rode `node tools/gerar-idiomas.mjs`), `node tools/telas.mjs checar` (texto cortado, todos os idiomas e tamanhos).
- Ao mudar ou criar texto: edite pt-BR e en, traduza nos outros 42, rode as três conferências.
