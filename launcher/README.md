# Launcher vblank.lab

Launcher e build de um port não oficial para PC, baseado no **larp/gellhorn** e em outros ports da comunidade.
O objetivo é rodar liso e bonito em PC modesto.

- **Não** inclui, não distribui e não baixa arquivos do jogo. Você precisa do seu próprio dump.
- Código aberto, licença **GPLv3** (veja `../LICENSE`).

## Como usar

Você só precisa do `.exe` e do seu próprio dump do jogo. O launcher baixa a build sozinho.

1. Baixe o [vblank.lab.exe](https://github.com/vblank-lab/vblank/releases/latest/download/vblank.lab.exe). É um arquivo só: não tem instalador e não pede administrador.
2. Abra o arquivo. Ele cria a pasta `C:\vblank.lab\` (dá para mudar o local) com `dump\`, `builds\`, `cache\`, `logs\` e `saves\`.
3. O launcher pede uma coisa por vez. Em **"Onde está o seu jogo?"**, escolha a pasta do seu dump: ele é usado no lugar onde está, sem copiar nada. Se preferir, copie o dump para `C:\vblank.lab\dump\`.
4. Quando aparecer **"Tudo pronto"**, escolha a qualidade com esquerda e direita e aperte **Jogar**. Funciona com controle, teclado e mouse.

Tudo o que foi conferido, as opções, a ajuda e o registro ficam em **Detalhes**, no canto de baixo.

O launcher usa o WebView2 da Microsoft, que já vem no Windows 11 e no Windows 10 atualizado. Se faltar, ele avisa e abre a página oficial para instalar. Só abre um launcher por vez: abrir de novo traz a mesma janela.

### Qualidade

| Qualidade | O que é |
|---|---|
| Fiel 1:1 | Igual ao console. |
| Leve | Quase igual ao console e mais liso. Corta só o que não aparece. |
| Personalizado | Parte da Fiel ou da Leve e você escolhe o resto. |
| Média | Em breve: ainda não foi validada no jogo. |
| Máxima | Em breve: ainda não foi validada no jogo. |

O launcher começa na qualidade recomendada para a sua placa de vídeo. Em placas NVIDIA RTX, usa o DLSS; nas AMD Radeon com suporte, o FSR 4; nas outras, o FSR 3.
O frame generation começa desligado: dentro do jogo, **F11** liga e desliga. Nessas qualidades, o ray tracing nunca é desligado por inteiro.

A primeira abertura monta os shaders e pode levar de 10 a 40 minutos, ou mais em PCs lentos. As próximas são rápidas.

## Segurança

- O launcher e a build se atualizam sozinhos, pelo GitHub Releases, e nunca com o jogo aberto. O download continua de onde parou.
- O launcher só baixa por HTTPS (a única exceção é um servidor de teste na rede local, com um `vblank.lab.fonte.txt` ao lado do exe) e só executa o que estiver assinado (ed25519/minisign, chave pública embutida) e com o SHA-256 conferido.
- A lista de arquivos da build é assinada e conferida de novo a cada **Jogar**. Se algum arquivo mudou, ele não executa.
- A extração do zip recusa caminhos que tentem sair da pasta, links e arquivos que inflam demais.
- No dump, atalhos (links e junções) que apontem para fora da pasta do jogo são recusados.
- **Nada é enviado sem a sua permissão.** Na abertura, o launcher pergunta se você quer ajudar com relatórios. Sem o seu sim, nada sai do PC, e dá para desligar a qualquer momento em **Detalhes**.
  - Vai: placa de vídeo, processador, memória, Windows, idioma, versões, ajustes, tempos, FPS, erros e o fim do registro do jogo, com um número sorteado para a instalação.
  - Não vai: seu nome, nome do PC, pastas, saves, e-mail ou outros programas. O seu endereço de internet (IP) não é gravado.
  - Os relatórios são apagados 30 dias depois, e **Detalhes** tem um botão para apagar antes. Ficam só médias por placa, sem número de instalação.
- **Fale com a gente** manda o que você escrever, a placa de vídeo, o idioma, as versões e o número da instalação e, se você marcar, o relatório da última partida. As mensagens ficam por até 180 dias, para a resposta aparecer no launcher.
- No PC, as suas escolhas e os caminhos ficam em `%LOCALAPPDATA%\vblank.lab\launcher.json`.

## Estrutura do repositório

```
launcher/        launcher (Rust + Tauri 2, interface em HTML/CSS/JS puro)
  core/          lógica testável: pastas, dump, assinatura, download, extração, perfis, lançamento
  app/           janela e comandos
  ui/            interface e idiomas (ui/i18n/*.json)
  dados/         perfis.json, dump-requisitos.json, chave pública
  tools/         assinar, larp-falso (testes), scripts
build/           a build do port (entra depois)
  patches/       mudanças nossas no larp; progresso-shaders.patch faz o log contar os shaders montados,
                 e sem ela o launcher mostra só a etapa e o tempo já passado, nunca uma porcentagem inventada
```

### Compilar e testar

```powershell
cd launcher
.\tools\testar.ps1                      # testes (núcleo + ponta a ponta)
cargo build -p vblank-launcher --release
.\tools\compilar.ps1 -Saida <pasta>      # exe de distribuição, sem caminhos do PC dentro
node tools\telas.mjs checar              # interface: texto cortado ou sobreposto, 12 idiomas e vários tamanhos
node tools\telas.mjs navegar             # interface: teclado, Xbox e PlayStation, e a animação parando
```

Para publicar, veja `../RELEASES.md`.

### Traduzir

Os textos ficam em `launcher/ui/i18n/<idioma>.json`. Para corrigir uma tradução ou criar um idioma novo, copie o `en.json`, traduza só os valores, mantenha os `{marcadores}` e não use reticências.
Para ver o resultado sem compilar, rode `node launcher/tools/servir-ui.mjs` e abra `http://127.0.0.1:4317/?demo=pronto&lang=<idioma>`.

## Créditos

- **larp** e **gellhorn**: o port em que esta build se baseia (GPLv3).
- Os outros ports e as correções da comunidade, creditados nas notas de cada build.
- SDL 3 e SDL_GameControllerDB (controles), AMD FidelityFX e DirectX 12 Agility SDK: veja `launcher/dados/THIRD_PARTY.md`.
- Fontes: JetBrains Mono e Archivo (SIL Open Font License, em `launcher/ui/fontes/`).

Este projeto não tem ligação com a Rockstar Games nem com a Take-Two. Todas as marcas pertencem aos seus donos.

Comunidade: https://fluxer.gg/5QO5Z1Wg
