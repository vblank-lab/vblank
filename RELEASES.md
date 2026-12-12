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
