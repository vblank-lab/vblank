# Empacota uma build pronta (pasta com bin\larp.exe dentro) para o canal "build":
#   vblank-build-<versao>.zip (+ .minisig), latest.json (+ .minisig) e um resumo.
#
#   .\tools\empacotar-build.ps1 -Pasta <build> -Versao 0.1.0 -Saida <pasta> `
#       [-NotasPt "..."] [-NotasEn "..."] [-Serial <n>] [-UrlBase <url/>] [-Chave <arquivo .key>]
#
# O que entra: bin\ inteiro (larp.exe, D3D12\, fsr\, shader-replace\ ...) menos símbolos e logs,
# + SDL3.dll oficial e gamecontrollerdb.txt (versões fixas, SHA-256 conferido), perfis.json,
# dump-requisitos.json, THIRD_PARTY.md e files.json assinado (SHA-256 de cada arquivo).
# Se o larp.exe usa o Visual C++ (VCRUNTIME140, MSVCP140), as DLLs oficiais entram junto: PC recém-formatado não tem.
# O que fica de fora (é da máquina, não da build): cache\, data\, logs\, game-dir.txt, options.ini.
# Nenhum arquivo do jogo entra: o script recusa a pasta se achar .rpf, .xvd ou o exe do jogo.
#
# -UrlBase: onde o zip vai morar. Vazio = mesma pasta do latest.json (servidor da LAN).
# Para o GitHub: https://github.com/vblank-lab/vblank/releases/download/build-v<versao>/
# A chave padrão é a oficial do _cofre (a senha fica em <chave>.senha, ao lado dela).
param(
    [Parameter(Mandatory)][string]$Pasta,
    [Parameter(Mandatory)][ValidatePattern('^[0-9A-Za-z][0-9A-Za-z.\-_+]{0,31}$')][string]$Versao,
    [Parameter(Mandatory)][string]$Saida,
    [string]$NotasPt = '',
    [string]$NotasEn = '',
    [long]$Serial = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds(),
    [string]$UrlBase = '',
    [string]$Chave = (Join-Path $PSScriptRoot '..\..\..\_cofre\launcher-assinatura\vblank-lab.key'),
    [string]$Assinar = '',
    [string]$Terceiros = (Join-Path ([IO.Path]::GetTempPath()) 'vblank-terceiros'),
    [string]$Requisitos = '',   # outro dump-requisitos.json (só o teste ponta a ponta usa)
    [string]$Perfis = '',       # outro perfis.json: só o pacote de TESTE LOCAL usa; nunca com -UrlBase
    [string]$RuntimeVc = '',    # pasta Microsoft.VC143.CRT; vazio = a do Visual Studio instalado
    [int]$EspacoGb = 20
)
$ErrorActionPreference = 'Stop'
$ws = Resolve-Path (Join-Path $PSScriptRoot '..')
function Passo($m) { "[build] $m" }

# versões fixas dos terceiros: trocar aqui = rever o hash
$SDL = @{ versao = '3.4.22'; zip = 'SDL3-3.4.22-win32-x64.zip'
    url = 'https://github.com/libsdl-org/SDL/releases/download/release-3.4.22/SDL3-3.4.22-win32-x64.zip'
    zip_sha256 = '274a51d063f1e66dc4a529af80e52e5f9de382be3f045b84f0560d76b277f417'
    dll_sha256 = '6cffcf8abea2d0368ac7685e1e9bdf02a4f8d02bc33f623801f5898de70c9aa1' }
# NVIDIA DLSS 310.9.16 (produção, não a de desenvolvimento): só dos repositórios oficiais, assinatura da NVIDIA conferida.
# Entram sem mudança em bin\dlss, onde o larp procura. O larp só as usa em placa RTX; nunca DLL modificada.
$DLSS = @{ tag = 'v310.9.16'; licenca_sha256 = 'd4216e39ebef5f9b50a6712ebb37beeb5379862a67733a9999c651f21592aaf0'
    dlls = [ordered]@{
        'nvngx_dlss.dll'  = 'd00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e'
        'nvngx_dlssg.dll' = '8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7' } }
$GCDB = @{ commit = '7593c5fe37f730b9a0dba7f60e1cb2d22ee6e4de'
    url = 'https://raw.githubusercontent.com/mdqinc/SDL_GameControllerDB/7593c5fe37f730b9a0dba7f60e1cb2d22ee6e4de/gamecontrollerdb.txt'
    sha256 = '5156e1b381397ae7d06644d28967668fa9efa17fa3764a0d78d9761a6006c61d' }

function Sha($f) { (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash.ToLower() }
function Baixar-Conferido($url, $destino, $sha) {
    if (-not (Test-Path $destino) -or (Sha $destino) -ne $sha) {
        Invoke-WebRequest -Uri $url -OutFile $destino -UseBasicParsing
    }
    if ((Sha $destino) -ne $sha) { Remove-Item $destino; throw "SHA-256 errado em $url" }
}

$Pasta = (Resolve-Path $Pasta).Path
if (-not (Test-Path (Join-Path $Pasta 'bin\larp.exe'))) { throw "não parece uma build: falta bin\larp.exe em $Pasta" }
$proibidos = Get-ChildItem -LiteralPath (Join-Path $Pasta 'bin') -Recurse -File -Force | ? { $_.Extension -in '.rpf', '.xvd', '.xvc' -or $_.Name -ieq 'game_scarlett_master.exe' }
if ($proibidos) { throw "arquivo do jogo dentro da build: $($proibidos[0].FullName)" }

if (-not $Assinar) {
    Passo 'compilando a ferramenta de assinatura'
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
    $alvo = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $ws 'target' }
    Push-Location $ws; $env:CARGO_TARGET_DIR = $alvo
    cargo build -q -j 4 --release -p vblank-assinar; if ($LASTEXITCODE) { Pop-Location; throw 'build vblank-assinar' }
    Pop-Location
    $Assinar = Join-Path $alvo 'release\vblank-assinar.exe'
}
if (-not (Test-Path $Chave)) { throw "chave não encontrada: $Chave" }
function Assinar-Arq($arq) { & $Assinar assinar $Chave $arq | Out-Null; if ($LASTEXITCODE) { throw "assinar $arq" } }

New-Item -ItemType Directory -Force $Saida, $Terceiros | Out-Null
$Saida = (Resolve-Path $Saida).Path
$stage = Join-Path $Saida ".montando-$Versao"
Remove-Item -Recurse -Force $stage -EA 0
New-Item -ItemType Directory -Force "$stage\bin" | Out-Null

Passo "copiando bin\ de $Pasta"
$fora = @()
Get-ChildItem -LiteralPath (Join-Path $Pasta 'bin') -Recurse -File -Force | % {
    $rel = $_.FullName.Substring($Pasta.Length + 1)
    if ($_.Extension -in '.pdb', '.log', '.tmp' -or $rel -match '\\logs\\') { $fora += $rel; return }
    $dst = Join-Path $stage $rel
    New-Item -ItemType Directory -Force (Split-Path $dst) | Out-Null
    Copy-Item -LiteralPath $_.FullName $dst
}
# extras\save-pronto (se a build traz): vai inteiro para o pacote, entra no files.json e é conferido como o resto
$extras = Join-Path $Pasta 'extras\save-pronto'
if (Test-Path -LiteralPath $extras) {
    Passo 'copiando extras\save-pronto'
    Get-ChildItem -LiteralPath $extras -Recurse -File -Force | % {
        $dst = Join-Path $stage $_.FullName.Substring($Pasta.Length + 1)
        New-Item -ItemType Directory -Force (Split-Path $dst) | Out-Null
        Copy-Item -LiteralPath $_.FullName $dst
    }
}
Get-ChildItem -LiteralPath $Pasta -Force | ? { $_.Name -notin 'bin', 'extras' } | % { $fora += $_.Name + $(if ($_.PSIsContainer) { '\' } else { '' }) }

$usaVc = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes("$stage\bin\larp.exe")) -match '(?i)(VCRUNTIME140|MSVCP140)\S*\.dll'
if ($usaVc) {
    $falta = 'vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll' | ? { -not (Test-Path "$stage\bin\$_") }
    if ($falta) {
        if (-not $RuntimeVc) { $RuntimeVc = (Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\Microsoft.VC14?.CRT", "$env:ProgramFiles\Microsoft Visual Studio\*\*\VC\Redist\MSVC\*\x64\Microsoft.VC14?.CRT" -Directory -EA 0 | Sort-Object FullName | Select-Object -Last 1).FullName }
        if (-not $RuntimeVc) { throw "o larp.exe precisa de $($falta -join ', '), que não estão na build nem no Visual Studio deste PC (use -RuntimeVc)" }
        Passo "Visual C++: $($falta -join ', ')"
        foreach ($f in $falta) {
            $o = Join-Path $RuntimeVc $f
            $a = Get-AuthenticodeSignature -LiteralPath $o
            if ($a.Status -ne 'Valid' -or $a.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw "$o não tem a assinatura da Microsoft" }
            Copy-Item -LiteralPath $o "$stage\bin\$f"
        }
    }
}

Passo "SDL3 $($SDL.versao) e gamecontrollerdb ($($GCDB.commit.Substring(0, 7)))"
$sdlZip = Join-Path $Terceiros $SDL.zip
Baixar-Conferido $SDL.url $sdlZip $SDL.zip_sha256
$sdlDir = Join-Path $Terceiros 'sdl'
Remove-Item -Recurse -Force $sdlDir -EA 0
Expand-Archive $sdlZip $sdlDir
if ((Sha "$sdlDir\SDL3.dll") -ne $SDL.dll_sha256) { throw 'SDL3.dll com SHA-256 errado' }
Copy-Item "$sdlDir\SDL3.dll" "$stage\bin\SDL3.dll" -Force
$arqDb = Join-Path $Terceiros 'gamecontrollerdb.txt'
Baixar-Conferido $GCDB.url $arqDb $GCDB.sha256
Copy-Item $arqDb "$stage\bin\gamecontrollerdb.txt" -Force

Passo "NVIDIA DLSS $($DLSS.tag)"
New-Item -ItemType Directory -Force "$stage\bin\dlss" | Out-Null
foreach ($d in $DLSS.dlls.GetEnumerator()) {
    $arq = Join-Path $Terceiros "dlss-$($DLSS.tag)-$($d.Key)"
    Baixar-Conferido "https://raw.githubusercontent.com/NVIDIA/DLSS/$($DLSS.tag)/lib/Windows_x86_64/rel/$($d.Key)" $arq $d.Value
    $a = Get-AuthenticodeSignature -LiteralPath $arq
    if ($a.Status -ne 'Valid' -or $a.SignerCertificate.Subject -notmatch 'O=NVIDIA Corporation') { throw "$($d.Key) não tem a assinatura da NVIDIA" }
    Copy-Item -LiteralPath $arq "$stage\bin\dlss\$($d.Key)"
}
$licNv = Join-Path $ws 'dados\licenca-nvidia-dlss.txt'
if ((Sha $licNv) -ne $DLSS.licenca_sha256) { throw 'licenca-nvidia-dlss.txt mudou: rever o hash' }
Copy-Item $licNv "$stage\bin\dlss\LICENSE-NVIDIA-RTX-SDKs.txt"

Passo 'perfis, requisitos do dump e créditos'
# variável de bancada (LARP_BENCH_CMD) só entra no pacote de teste local: o perfis.json do repositório nunca a leva
# e um pacote com endereço público (-UrlBase) nunca a leva, venha o perfis de onde vier
$perfisArq = if ($Perfis) { (Resolve-Path $Perfis).Path } else { Join-Path $ws 'dados\perfis.json' }
$perfisTxt = [IO.File]::ReadAllText($perfisArq)
if ($perfisTxt -match 'LARP_BENCH_CMD|LARP_AMD_GLASS_PREPASS' -and (-not $Perfis -or $UrlBase)) { Remove-Item -Recurse -Force $stage; throw "o perfis.json de um pacote do repositório ou público não pode ter LARP_BENCH_CMD nem LARP_AMD_GLASS_PREPASS ($perfisArq)" }
Copy-Item $perfisArq "$stage\perfis.json"
Copy-Item $(if ($Requisitos) { $Requisitos } else { Join-Path $ws 'dados\dump-requisitos.json' }) "$stage\dump-requisitos.json"
Copy-Item (Join-Path $ws 'dados\THIRD_PARTY.md') "$stage\THIRD_PARTY.md"
Copy-Item (Join-Path $ws '..\LICENSE') "$stage\LICENSE.txt"

Passo 'procurando caminhos pessoais dentro dos arquivos'
$pessoais = Get-ChildItem -LiteralPath $stage -Recurse -File | % {
    $arq = $_
    $m = [regex]::Matches([Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($arq.FullName)), '(?i)[a-z]:[\\/]{1,2}users[\\/]{1,2}(?!public)[\w. -]{2,40}[\\/]')
    $m | % { "$($arq.Name): $($_.Value)" }
} | Sort-Object -Unique
if ($pessoais) {
    $aviso = "a build leva o nome de usuário de quem compilou ($($pessoais[0])). Recompile com RUSTFLAGS=--remap-path-prefix, como em compilar.ps1"
    if ($UrlBase) { Remove-Item -Recurse -Force $stage; throw $aviso }   # vai ser pública: não sai assim
    Write-Warning $aviso
}

Passo 'files.json (SHA-256 de cada arquivo) e assinatura'
$lista = [ordered]@{}
Get-ChildItem -LiteralPath $stage -Recurse -File | Sort-Object { $_.FullName.Substring($stage.Length + 1).Replace('\', '/') } -Culture '' | % {
    $lista[$_.FullName.Substring($stage.Length + 1).Replace('\', '/')] = Sha $_.FullName
}
[ordered]@{ versao = $Versao; arquivos = $lista } | ConvertTo-Json -Depth 4 | Set-Content "$stage\files.json" -Encoding utf8NoBOM -NoNewline
Assinar-Arq "$stage\files.json"

$nomeZip = "vblank-build-$Versao.zip"
$zip = Join-Path $Saida $nomeZip
Passo "zip $nomeZip"
Remove-Item $zip, "$zip.minisig" -EA 0
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($stage, $zip, [IO.Compression.CompressionLevel]::Optimal, $false)
Assinar-Arq $zip

$notas = [ordered]@{}
if ($NotasPt) { $notas['pt-BR'] = $NotasPt }
if ($NotasEn) { $notas['en'] = $NotasEn }
$man = [ordered]@{
    esquema   = 1
    canal     = 'build'
    serial    = $Serial
    espaco_gb = $EspacoGb
    build     = [ordered]@{ versao = $Versao; url = "$UrlBase$nomeZip"; sha256 = (Sha $zip); tamanho = (Get-Item $zip).Length }
    notas     = $notas
    terceiros = [ordered]@{
        sdl3             = [ordered]@{ versao = $SDL.versao; zip_sha256 = $SDL.zip_sha256; dll_sha256 = $SDL.dll_sha256 }
        gamecontrollerdb = [ordered]@{ commit = $GCDB.commit; sha256 = $GCDB.sha256 }
    }
}
$man | ConvertTo-Json -Depth 5 | Set-Content "$Saida\latest.json" -Encoding utf8NoBOM -NoNewline
Assinar-Arq "$Saida\latest.json"
Remove-Item -Recurse -Force $stage

$mb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Passo "pronto em $Saida"
"  $nomeZip  $mb MB  sha256 $(Sha $zip)"
"  $($lista.Count) arquivos na build; fora (da máquina): $(($fora | Select -Unique) -join ', ')"
"  serial $Serial; para testar na LAN, ponha ao lado do vblank.lab.exe um vblank.lab.fonte.txt com:"
"    build=http://<ip-deste-pc>:<porta>/latest.json"
