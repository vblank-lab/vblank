<p align="center">
  <img src="logo.jpg" width="120" alt="vblank.lab">
</p>

<h1 align="center">vblank</h1>

<p align="center"><b>vblank.lab</b> · laboratório de lisura · frame pacing lab</p>

---

## Baixar e jogar

### ⬇️ [Baixar o vblank.lab.exe](https://github.com/vblank-lab/vblank/releases/latest/download/vblank.lab.exe)

1. Baixe o `vblank.lab.exe`. É um arquivo só: sem instalador, sem administrador, sem baixar código.
2. Abra. Se o Windows avisar que não conhece o programa, clique em **Mais informações** e em **Executar assim mesmo** (o exe ainda não tem certificado pago).
3. Escolha a pasta do **seu próprio dump** do jogo. O launcher baixa a build sozinho.
4. Escolha a qualidade e aperte **Jogar**.

A primeira abertura monta os shaders e pode levar de 10 a 40 minutos, ou mais em PCs lentos. As próximas são rápidas.

**Ainda em teste.** Novidades do launcher 0.3.1 e da build 0.3.0: menu de mods novo dentro do jogo (**F4**, ou segure **LB + RB + Menu** no controle), tempo mais perto do real no preparo dos shaders, abertura nova no launcher e um canto de suporte, com resposta no próprio launcher. Relatórios só são enviados se você aceitar ([o que vai e o que não vai](launcher/README.md#segurança)). A nossa máquina de referência é uma AMD RX 6600M; em NVIDIA ainda estamos começando a testar. Defeitos conhecidos: pontilhado e rastro atrás de carros em movimento, e imagem repetida embaixo do carro com a geração de quadros ligada (**F11** liga e desliga; começa desligada).

Mais detalhes em [launcher/README.md](launcher/README.md). O código-fonte da build vai junto em cada [release](https://github.com/vblank-lab/vblank/releases).

## O que é

O **vblank.lab** é um laboratório aberto de **desempenho e lisura de imagem** para o port de PC que a comunidade vem construindo.
O nome vem do *vertical blank*: o instante em que o monitor termina um quadro e começa o próximo. É ali que um jogo parece liso ou engasgado, e é ali que a gente trabalha.

A nossa build **não nasce do zero**. Ela se apoia no trabalho de vários projetos da comunidade, estuda cada versão nova que sai, aproveita o que funciona e soma correções e otimizações próprias, sempre testadas e medidas antes de entrar. É um trabalho de curadoria e engenharia, feito com muito carinho.

## Objetivo

- **Rodar liso e bonito em PC modesto**, de verdade, sem trocar a imagem por número.
- Medir tudo: FPS base e com geração de quadros, ritmo dos quadros, engasgos, temperatura e memória.
- Toda mudança só entra se a imagem e a fluidez melhorarem juntas.
- 30 FPS é o ponto de partida, não o teto.

Máquina de referência: Xeon E5-2680 v4 · 16 GB · RX 6600M 8 GB · 1080p, testada de 60 a 144 Hz.

## Configurações

| | Ideia | Estado |
|---|---|---|
| **config1** | Imagem fiel ao original (1:1) com o máximo de FPS e estabilidade. Só entra otimização que não muda a imagem. | no launcher como **Fiel 1:1** |
| **config2** | Para PC bem fraco: troca um pouco de qualidade por FPS, com cada corte escolhido a dedo. | primeira versão no launcher, como **Leve** |

## O que este repositório NÃO tem

- **Nenhum arquivo do jogo**: nem dump, nem asset, nem o executável. Nunca vamos distribuir isso.
- A build traz shaders de substituição, vindos do larp e ajustados por nós. Boa parte foi traduzida dos shaders do jogo, como nos outros ports da comunidade.
- Para usar qualquer build você precisa ter a sua **própria cópia legítima** do jogo.
- Projeto independente, sem relação com a desenvolvedora ou a editora do jogo.

O código segue a licença dos projetos em que se baseia (GPL-3.0, veja [LICENSE](LICENSE)), com crédito a cada um deles.

## Acompanhe

- 🌐 Site: [vblank.pages.dev](https://vblank.pages.dev)
- 🔴 Lives de desenvolvimento: [youtube.com/@vblanklab](https://www.youtube.com/@vblanklab)
- 💬 Comunidade: [fluxer.gg/5QO5Z1Wg](https://fluxer.gg/5QO5Z1Wg)
- 𝕏 [x.com/vblanklab](https://x.com/vblanklab)

---

<sub>English: vblank.lab is an open performance & frame-pacing lab for the community PC port. Our build is not written from scratch: it builds on several community projects, audits every new release and adds our own measured fixes. Goal: smooth and faithful (1:1) on modest hardware. Just download vblank.lab.exe and point it to your own dump: it fetches the build by itself. No game files or dumps are distributed here; the build ships replacement shaders, many of them translated from the game's own, as other community ports do; you need your own legitimate copy.</sub>
