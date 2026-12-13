# Como publicar

O launcher e a build são publicados separados, no mesmo repositório (`vblank-lab/vblank`),
só com o GitHub Releases. O launcher não usa token nem a API: baixa arquivos por HTTPS.

| Release (tag) | O que tem | Muda? |
|---|---|---|
| `launcher-vX.Y.Z` | `vblank.lab.exe`, `vblank.lab.exe.minisig` | nunca depois de publicada |
| `build-vX.Y.Z` | `vblank-build-X.Y.Z.zip`, `.zip.minisig` | nunca depois de publicada |
| `canal-launcher` | `latest.json`, `latest.json.minisig` | a cada launcher novo |
| `canal-build` | `latest.json`, `latest.json.minisig` | a cada build nova |

As duas `canal-*` são ponteiros de tag fixa: o launcher só lê essas duas. Assim a release mais
nova de um canal não esconde a do outro, o que aconteceria com `releases/latest`.

## Build nova

```powershell
.\launcher\tools\empacotar-build.ps1 -Pasta <pasta com bin\larp.exe> -Versao 0.1.0 -Saida <saída> `
    -UrlBase https://github.com/vblank-lab/vblank/releases/download/build-v0.1.0/ `
    -NotasPt "O que mudou, em 1 a 3 linhas." -NotasEn "What changed, in 1 to 3 lines."
```

O empacotador inclui as DLLs do Visual C++ quando o `larp.exe` precisa delas (o PC de compilação tem, o dos outros talvez não).
Com `-UrlBase`, ele recusa uma build com `C:\Users\<nome>` dentro: compile o larp com
`RUSTFLAGS="--remap-path-prefix=<pasta do cargo>=cargo --remap-path-prefix=<fontes>=src"`.

1. Crie a release `build-v0.1.0` com o `.zip` e o `.zip.minisig`.
2. Só depois troque os dois arquivos de `canal-build` pelo `latest.json` e o `.minisig` novos.

## Launcher novo

1. Aumente `version` em `launcher/Cargo.toml` e em `launcher/app/tauri.conf.json`.
2. Compile com `.\launcher\tools\compilar.ps1 -Saida <dist>`. Ele falha se o exe levar caminhos do PC.
3. Empacote:

```powershell
.\launcher\tools\empacotar-launcher.ps1 -Exe <dist>\vblank.lab.exe -Versao 0.1.1 -Saida <saída> `
    -UrlBase https://github.com/vblank-lab/vblank/releases/download/launcher-v0.1.1/
```

4. Crie `launcher-v0.1.1` com o exe e o `.minisig`; depois atualize `canal-launcher`.

### Notas do launcher 0.3.0 (para `-NotasPt` e `-NotasEn`)

- PT: `Novo perfil Personalizado: parta da Fiel 1:1 ou da Leve e escolha console, resolução, upscaler, limite de FPS, geração de quadros (2x a 6x, em qualquer placa), ray tracing, Reflex e Anti-Lag 2, e abra as opções avançadas, as mesmas do menu F10 do jogo. O launcher agora reconhece a sua placa de vídeo e o seu processador ao abrir e já deixa o melhor escolhido (DLSS nas placas NVIDIA RTX, FSR 4 nas Radeon novas, FSR 3 nas outras). O menu F10 e o F11 do jogo ficam livres: o launcher grava o padrão uma vez e nunca sobrescreve o que você muda no jogo; se você mudar algo no F10, ele passa para o Personalizado e guarda tudo. O launcher também avisa quando o cache de shaders precisa ser refeito por mudança de conta ou de administrador.`
- EN: `New Custom profile: start from Faithful 1:1 or Light and choose console, resolution, upscaler, FPS limit, frame generation (2x to 6x, on any card), ray tracing, Reflex and Anti-Lag 2, and open the advanced options, the same as the game's F10 menu. The launcher now detects your graphics card and processor when it opens and already picks the best (DLSS on NVIDIA RTX cards, FSR 4 on new Radeons, FSR 3 on the others). The game's F10 menu and F11 stay free: the launcher writes the defaults once and never overwrites what you change in the game; if you change something in F10, it moves to Custom and keeps everything. The launcher also warns when the shader cache must be rebuilt because the account or administrator mode changed.`

### Build com DLSS (próxima build)

`empacotar-build.ps1` passa a incluir `bin\dlss\nvngx_dlss.dll` e `nvngx_dlssg.dll` (NVIDIA DLSS 310.9.16, versão de produção, copiadas sem mudança de `NVIDIA/DLSS` tag `v310.9.16`, assinatura digital da NVIDIA conferida, SHA-256 fixo no script) e a licença da NVIDIA ao lado. O pacote cresce cerca de 66 MB descompactado e 35 MB no zip. O settings.ini, o F10 e o F11 não dependem disso: sem os arquivos o launcher usa o FSR 3.

## Regras

- Só `launcher-vX.Y.Z` é publicada com `--latest`; as outras levam `--latest=false`. O botão de baixar do
  README aponta para `releases/latest/download/vblank.lab.exe`.
- O `serial` do manifesto só cresce (o padrão é a hora atual). Para voltar atrás, publique a
  versão antiga com número novo: o launcher recusa manifesto com serial menor.
- A chave privada nunca entra no repositório nem no CI. Guarde uma cópia fora do PC: sem ela,
  os launchers já instalados não aceitam mais nenhuma atualização.
- Nunca inclua arquivos do jogo. O `empacotar-build.ps1` recusa `.rpf` e o exe do jogo.

## Testar na rede local, sem publicar

1. Empacote sem `-UrlBase`, com a build em `srv\build` e o launcher em `srv\launcher`.
2. Sirva a pasta: `$env:VBLANK_HOST='0.0.0.0'; node .\launcher\tools\servir-ui.mjs 8080 <srv>`
3. Ponha ao lado do `vblank.lab.exe` um `vblank.lab.fonte.txt`:

```
build=http://<ip>:8080/build/latest.json
launcher=http://<ip>:8080/launcher/latest.json
```

HTTP só vale para IP de rede local e só com esse arquivo. As assinaturas são conferidas do mesmo jeito.
