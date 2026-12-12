# Empacota o launcher para o canal "launcher": vblank.lab.exe (+ .minisig) e latest.json (+ .minisig).
#   .\tools\empacotar-launcher.ps1 -Exe <vblank-launcher.exe> -Versao 0.1.1 -Saida <pasta> `
#       [-NotasPt "..."] [-NotasEn "..."] [-Serial <n>] [-UrlBase <url/>] [-Chave <arquivo .key>]
# -Versao tem de ser a do exe (Cargo.toml); o launcher só troca por uma versão maior que a dele.
# Para o GitHub: -UrlBase https://github.com/vblank-lab/vblank/releases/download/launcher-v<versao>/
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][ValidatePattern('^[0-9][0-9A-Za-z.\-_+]{0,31}$')][string]$Versao,
    [Parameter(Mandatory)][string]$Saida,
    [string]$NotasPt = '',
    [string]$NotasEn = '',
    [long]$Serial = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds(),
    [string]$UrlBase = '',
    [string]$Chave = (Join-Path $PSScriptRoot '..\..\..\_cofre\launcher-assinatura\vblank-lab.key'),
    [string]$Assinar = '',
    [switch]$Simular   # teste: aceita -Versao diferente da de dentro do exe
)
$ErrorActionPreference = 'Stop'
$ws = Resolve-Path (Join-Path $PSScriptRoot '..')
function Sha($f) { (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash.ToLower() }
if (-not $Assinar) {
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
    $alvo = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $ws 'target' }
    Push-Location $ws; $env:CARGO_TARGET_DIR = $alvo
    cargo build -q -j 4 --release -p vblank-assinar; if ($LASTEXITCODE) { Pop-Location; throw 'build vblank-assinar' }
    Pop-Location
    $Assinar = Join-Path $alvo 'release\vblank-assinar.exe'
}
$dentro = (Get-Item $Exe).VersionInfo.ProductVersion
if (-not $Simular -and $dentro -ne $Versao) { throw "o exe é a versão '$dentro', não '$Versao' (mude em Cargo.toml e recompile, ou use -Simular num teste)" }
if ((Get-Item $Exe).Length -gt 64MB) { throw 'exe grande demais (limite 64 MB)' }
New-Item -ItemType Directory -Force $Saida | Out-Null
$dst = Join-Path $Saida 'vblank.lab.exe'
Copy-Item $Exe $dst -Force
& $Assinar assinar $Chave $dst | Out-Null; if ($LASTEXITCODE) { throw 'assinar exe' }
$notas = [ordered]@{}
if ($NotasPt) { $notas['pt-BR'] = $NotasPt }
if ($NotasEn) { $notas['en'] = $NotasEn }
[ordered]@{
    esquema  = 1
    canal    = 'launcher'
    serial   = $Serial
    launcher = [ordered]@{ versao = $Versao; url = "${UrlBase}vblank.lab.exe"; sha256 = (Sha $dst); tamanho = (Get-Item $dst).Length }
    notas    = $notas
} | ConvertTo-Json -Depth 4 | Set-Content "$Saida\latest.json" -Encoding utf8NoBOM -NoNewline
& $Assinar assinar $Chave "$Saida\latest.json" | Out-Null; if ($LASTEXITCODE) { throw 'assinar manifesto' }
"[launcher] $Versao pronto em $Saida (sha256 $(Sha $dst))"
