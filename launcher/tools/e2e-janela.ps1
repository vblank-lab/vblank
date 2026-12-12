# Teste ponta a ponta com a JANELA de verdade (exe compilado com a feature "dev"), sem nada oficial:
#   1. um servidor local faz o papel do GitHub, com os dois canais (build/ e launcher/), montados pelos
#      próprios empacotadores (empacotar-build.ps1 e empacotar-launcher.ps1) com uma chave de teste;
#   2. o exe fica sozinho numa pasta com um vblank.lab.fonte.txt apontando para esse servidor;
#   3. ele finge ser a versão 0.0.1: na abertura acha o launcher novo, baixa, confere, troca o exe e reabre;
#   4. o exe novo baixa a build (com SDL3.dll e gamecontrollerdb.txt), confere e JOGA sozinho
#      (larp-falso grava o ambiente recebido), passando antes pela tela de shaders;
#   5. com o launcher aberto sai a build 0.1.1: a procura periódica acha e instala sozinha.
#   .\tools\e2e-janela.ps1 -Temp <pasta temporária>
param([Parameter(Mandatory)][string]$Temp, [int]$Porta = 4391)
$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$ws = Resolve-Path (Join-Path $PSScriptRoot '..')
$alvoDev = Join-Path $Temp 'target-dev'
Get-Process vblank.lab -EA 0 | ? { $_.Path -like "$Temp*" } | Stop-Process -Force -EA 0
# não apaga nada: a rodada anterior vai para o lado
$ant = Join-Path $Temp 'e2e'
if (Test-Path $ant) { Move-Item $ant "$ant-antigo-$(Get-Date -Format HHmmss)" }
$e = New-Item -ItemType Directory -Force (Join-Path $Temp 'e2e')
function Passo($m) { "[e2e] $m" }
function Sha($f) { (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash.ToLower() }

Passo 'compilando exe dev, assinar e larp-falso'
Push-Location $ws
$env:CARGO_TARGET_DIR = $alvoDev
cargo build -q -j 4 --release -p vblank-launcher --features dev; if ($LASTEXITCODE) { throw 'build dev' }
cargo build -q -j 4 --release -p vblank-assinar -p larp-falso; if ($LASTEXITCODE) { throw 'build ferramentas' }
Pop-Location
$assinar = Join-Path $alvoDev 'release\vblank-assinar.exe'
$exe = Join-Path $alvoDev 'release\vblank-launcher.exe'

Passo 'chave de teste'
& $assinar gerar (Join-Path $e 'chave-teste') (Join-Path $e 'teste.pub.b64') | Out-Null
$sk = Join-Path $e 'chave-teste\vblank-lab.key'

Passo 'build falsa como sai da compilação (bin\, cache\, logs\, game-dir.txt...)'
$orig = New-Item -ItemType Directory -Force (Join-Path $e 'build-origem')
New-Item -ItemType Directory -Force "$orig\bin\fsr", "$orig\cache\shaders", "$orig\logs", "$orig\data" | Out-Null
Copy-Item (Join-Path $alvoDev 'release\larp-falso.exe') "$orig\bin\larp.exe"
Set-Content "$orig\bin\fsr\LEIA.txt" 'fsr de teste'
Set-Content "$orig\bin\larp.pdb" 'simbolos'
Set-Content "$orig\cache\shaders\x.bin" 'cache da maquina'
Set-Content "$orig\logs\play.log" 'log'
Set-Content "$orig\game-dir.txt" 'D:\jogo\dump'
Set-Content "$orig\options.ini" 'frame_rate = 60'
# requisitos pequenos (mesmos nomes dos reais), para o dump falso não ocupar 200 GB
$req = Get-Content (Join-Path $ws 'dados\dump-requisitos.json') -Raw | ConvertFrom-Json
$req.arquivos | % { $_.min_mb = 0 }; $req.pastas | % { $_.min_mb = 0; $_.min_arquivos = 1 }; $req.exe_blake3_conhecido = $null
$reqArq = Join-Path $e 'requisitos-pequenos.json'
$req | ConvertTo-Json -Depth 5 | Set-Content $reqArq -Encoding utf8NoBOM

$srv = New-Item -ItemType Directory -Force (Join-Path $e 'srv')
& (Join-Path $PSScriptRoot 'empacotar-build.ps1') -Pasta $orig -Versao '0.1.0-e2e' -Saida "$srv\build" -Chave $sk -Assinar $assinar `
    -Requisitos $reqArq -Serial 1 -EspacoGb 1 -NotasPt 'Primeira build de teste.' -NotasEn 'First test build.'
if ($LASTEXITCODE) { throw 'empacotar build' }

Passo 'launcher "novo" (o mesmo exe com bytes a mais no fim, para ter outro SHA-256)'
$novoExe = Join-Path $e 'launcher-novo.exe'
Copy-Item $exe $novoExe
[IO.File]::AppendAllText($novoExe, "`nvblank-e2e-launcher-novo`n")
& (Join-Path $PSScriptRoot 'empacotar-launcher.ps1') -Exe $novoExe -Simular -Versao '0.1.0' -Saida "$srv\launcher" -Chave $sk -Assinar $assinar -Serial 1 -NotasPt 'Launcher de teste.'
$shaNovo = Sha "$srv\launcher\vblank.lab.exe"

Passo 'exe sozinho numa pasta, com o arquivo de fonte ao lado'
$app = New-Item -ItemType Directory -Force (Join-Path $e 'area-de-trabalho')
$exeApp = Join-Path $app 'vblank.lab.exe'
Copy-Item $exe $exeApp
@("# servidor de teste", "build=http://127.0.0.1:$Porta/build/latest.json", "launcher=http://127.0.0.1:$Porta/launcher/latest.json") | Set-Content (Join-Path $app 'vblank.lab.fonte.txt')

Passo 'dump falso e pasta'
$raiz = Join-Path $e 'vblank.lab'
$dump = New-Item -ItemType Directory -Force "$raiz\dump"
$req.arquivos | % { Set-Content (Join-Path $dump $_.nome) 'x' }
$req.pastas | % { New-Item -ItemType Directory -Force (Join-Path $dump $_.nome) | Out-Null; Set-Content (Join-Path $dump "$($_.nome)\a.rpf") 'x' }
# há uma lista de shaders de "antes": o launcher monta tudo antes de abrir o jogo, com a contagem na tela
New-Item -ItemType Directory -Force "$raiz\cache" | Out-Null
Set-Content "$raiz\cache\created-pipelines.bin" 'VICPSOS1'
$home_ = New-Item -ItemType Directory -Force (Join-Path $e 'home')
@{ raiz = $raiz; idioma = 'pt-BR'; perfil = 'leve' } | ConvertTo-Json | Set-Content "$home_\launcher.json"

Passo "servidor em 127.0.0.1:$Porta (com Range, para downloads retomáveis)"
$node = Start-Process node -ArgumentList (Join-Path $PSScriptRoot 'servir-ui.mjs'), $Porta, $srv -PassThru -WindowStyle Hidden
Start-Sleep 1
$ok = $true
function Falha($m) { "FALHA: $m"; $script:ok = $false }
try {
    Passo 'abrindo o launcher fingindo ser 0.0.1'
    $env:VBLANK_HOME = $home_
    $env:VBLANK_DEV_PUBKEY = (Get-Content (Join-Path $e 'teste.pub.b64') -Raw).Trim(); $env:VBLANK_AUTOJOGAR = '1'
    $env:VBLANK_DEV_VERSAO = '0.0.1'; $env:VBLANK_DEV_INTERVALO_S = '6'
    $env:LARP_LIXO_HERDADO = '1'
    $p = Start-Process $exeApp -PassThru
    $saida = "$raiz\saves\larp-falso-saida.txt"
    $t0 = Get-Date
    $aquecer = "$raiz\saves\larp-falso-aquecer.txt"
    while (-not (Test-Path $aquecer) -and ((Get-Date) - $t0).TotalSeconds -lt 90) { Start-Sleep -Milliseconds 300 }
    if (-not (Test-Path $aquecer)) { Falha 'não passou pelo aquecimento de shaders' }
    else {
        Start-Sleep 4
        $pidS = (Get-Process vblank.lab -EA 0 | ? { $_.Path -eq $exeApp } | Select -First 1).Id
        if ($pidS) { & (Join-Path $PSScriptRoot 'print-janela.ps1') -Processo $pidS -Saida (Join-Path $e 'janela-shaders.png') | Out-Null }
    }
    while (-not (Test-Path $saida) -and ((Get-Date) - $t0).TotalSeconds -lt 90) { Start-Sleep -Milliseconds 300 }
    $seg = [math]::Round(((Get-Date) - $t0).TotalSeconds, 1)
    if (-not (Test-Path $saida)) { throw 'o launcher não chegou a jogar em 90 s' }
    Passo "jogou em $seg s (abertura + atualização do launcher + download da build)"

    # 3. atualização do launcher
    if ((Sha $exeApp) -ne $shaNovo) { Falha 'o exe não foi trocado pelo launcher novo' } else { Passo 'exe trocado pelo launcher novo (SHA-256 confere)' }
    $vivos = Get-Process vblank.lab -EA 0 | ? { $_.Path -eq $exeApp }
    if (-not $vivos) { Falha 'o launcher não reabriu' } elseif ($vivos.Id -contains $p.Id) { Falha 'o processo antigo continua aberto' } else { Passo "reabriu sozinho (pid $($vivos[0].Id))" }

    # 4. build e jogo
    $txt = Get-Content $saida
    foreach ($esperado in 'run', '--execute', '-skipToIIS', 'LARP_DRAW_SCALE=0.7', "LARP_CACHE_DIR=$raiz\cache", "LARP_DATA_DIR=$raiz\saves") {
        if ($txt -notcontains $esperado) { Falha "falta $esperado" }
    }
    if ($txt -match 'LARP_LIXO_HERDADO') { Falha 'env herdado vazou' }
    if ($txt -match 'LARP_FRAME_GENERATION') { Falha 'o launcher nao pode forcar a geracao de quadros' }
    if ($txt -notcontains (Join-Path $dump 'game_scarlett_master.exe')) { Falha 'caminho do exe do jogo' }
    $b = "$raiz\builds\0.1.0-e2e"
    foreach ($f in 'bin\SDL3.dll', 'bin\gamecontrollerdb.txt', 'THIRD_PARTY.md', 'perfis.json', 'files.json.minisig') { if (-not (Test-Path "$b\$f")) { Falha "build sem $f" } }
    foreach ($f in 'bin\larp.pdb', 'cache', 'logs', 'game-dir.txt', 'options.ini') { if (Test-Path "$b\$f") { Falha "build trouxe $f (é da máquina)" } }
    Start-Sleep 2
    $pid2 = (Get-Process vblank.lab -EA 0 | ? { $_.Path -eq $exeApp } | Select -First 1).Id
    if ($pid2) { & (Join-Path $PSScriptRoot 'print-janela.ps1') -Processo $pid2 -Saida (Join-Path $e 'janela-depois-de-jogar.png') | Out-Null }

    # 5. build nova com o launcher aberto
    Passo 'publicando a build 0.1.1-e2e com o launcher aberto'
    & (Join-Path $PSScriptRoot 'empacotar-build.ps1') -Pasta $orig -Versao '0.1.1-e2e' -Saida "$srv\build" -Chave $sk -Assinar $assinar `
        -Requisitos $reqArq -Serial 2 -EspacoGb 1 -NotasPt 'Controles genéricos funcionam.' -NotasEn 'Generic controllers work.' | Out-Null
    $t1 = Get-Date
    while (((Get-Content "$raiz\builds\atual.txt" -EA 0) -ne '0.1.1-e2e') -and ((Get-Date) - $t1).TotalSeconds -lt 60) { Start-Sleep -Milliseconds 500 }
    if ((Get-Content "$raiz\builds\atual.txt" -EA 0) -ne '0.1.1-e2e') { Falha 'a build nova não entrou sozinha em 60 s' }
    else {
        Passo "build nova instalada sozinha em $([math]::Round(((Get-Date) - $t1).TotalSeconds, 1)) s"
        Start-Sleep 2
        if ($pid2) { & (Join-Path $PSScriptRoot 'print-janela.ps1') -Processo $pid2 -Saida (Join-Path $e 'janela-build-nova.png') | Out-Null }
        if (Test-Path "$raiz\builds\0.1.0-e2e") { Falha 'a build antiga ficou no disco' }
    }

    # 6. segunda cópia: chama a primeira e fecha
    Passo 'abrindo o exe outra vez'
    $seg2 = Start-Process $exeApp -PassThru
    if (-not $seg2.WaitForExit(8000)) { Falha 'a segunda cópia ficou aberta' }
    if (@(Get-Process vblank.lab -EA 0 | ? { $_.Path -eq $exeApp }).Count -ne 1) { Falha 'deveria haver um launcher só' }

    # 7. launcher fechado com o jogo aberto, e aberto de novo: acha o jogo e não abre outro
    Passo 'reabrindo o launcher com o jogo aberto'
    $log = "$raiz\logs\launcher.log"
    function Espera($seg, [scriptblock]$c) { $t = Get-Date; while (-not (& $c)) { if (((Get-Date) - $t).TotalSeconds -gt $seg) { return $false }; Start-Sleep -Milliseconds 300 }; $true }
    function Fecha { Get-Process vblank.lab -EA 0 | ? { $_.Path -eq $exeApp } | Stop-Process -Force; Start-Sleep 1 }
    function Jogos { @(Get-Process larp -EA 0 | ? { $_.Path -like "$raiz*" }).Count }
    Remove-Item env:VBLANK_DEV_VERSAO
    Set-Content "$raiz\saves\larp-falso-demorar" ''
    Fecha; $t7 = Get-Date; Start-Process $exeApp
    if (-not (Espera 60 { (Get-Item $saida).LastWriteTime -gt $t7 })) { Falha 'o jogo demorado não abriu' }
    Start-Sleep 2; Fecha; Remove-Item env:VBLANK_AUTOJOGAR
    $pj = Start-Process $exeApp -PassThru
    if (-not (Espera 10 { (Get-Content $log) -match 'o jogo já estava aberto' })) { Falha 'não percebeu o jogo aberto' }
    Start-Sleep 3
    & (Join-Path $PSScriptRoot 'print-janela.ps1') -Processo $pj.Id -Saida (Join-Path $e 'janela-jogo-ja-aberto.png') | Out-Null
    if ((Jogos) -gt 1) { Falha 'abriu um segundo jogo' }
    if (-not (Espera 40 { (Get-Content $log) -match 'o jogo fechou$' })) { Falha 'não percebeu o jogo fechar' }

    # 8. jogo que fecha com erro: motivo no registro
    Passo 'jogo que fecha com erro'
    Move-Item "$raiz\saves\larp-falso-demorar" "$raiz\saves\usado-demorar"; Set-Content "$raiz\saves\larp-falso-falhar" ''
    Fecha; $env:VBLANK_AUTOJOGAR = '1'; $pe = Start-Process $exeApp -PassThru
    if (-not (Espera 30 { (Get-Content $log) -match 'the host device was lost' })) { Falha 'o motivo da queda não foi para o registro' }
    Start-Sleep 2
    & (Join-Path $PSScriptRoot 'print-janela.ps1') -Processo $pe.Id -Saida (Join-Path $e 'janela-jogo-erro.png') | Out-Null

    # 9. PC sem o WebView2: caixa nativa, sem travar nem sumir
    Passo 'sem o WebView2'
    Fecha; $env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER = Join-Path $e 'nao-existe'
    $pw = Start-Process $exeApp -PassThru
    if (-not (Espera 10 { $pw.Refresh(); $pw.MainWindowHandle -ne 0 })) { Falha 'sem WebView2 o launcher não mostrou nada' }
    else { Start-Sleep 1; & (Join-Path $PSScriptRoot 'print-janela.ps1') -Processo $pw.Id -Saida (Join-Path $e 'janela-sem-webview2.png') | Out-Null }
    Remove-Item env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER

    "--- registro do launcher ---"; Get-Content "$raiz\logs\launcher.log"
    if (-not $ok) { throw 'e2e falhou' }
    'E2E OK'
} finally {
    Get-Process vblank.lab -EA 0 | ? { $_.Path -eq $exeApp } | Stop-Process -Force -EA 0
    Stop-Process -Id $node.Id -EA 0
    Get-Process larp -EA 0 | ? { $_.Path -like "$raiz*" } | Stop-Process -Force -EA 0
    Remove-Item env:WEBVIEW2_BROWSER_EXECUTABLE_FOLDER -EA 0
    Remove-Item env:VBLANK_*, env:LARP_LIXO_HERDADO -EA 0
}
