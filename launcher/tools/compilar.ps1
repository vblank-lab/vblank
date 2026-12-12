# Compila o exe de distribuição: vblank.lab.exe, sem caminhos nem nomes deste PC dentro dele.
#   .\tools\compilar.ps1 -Saida <pasta> [-J 4]
# O Rust grava no binário o caminho dos fontes (mensagens de pânico): aqui eles são trocados por
# nomes neutros e, no fim, o script confere o exe e falha se sobrar algum.
param([Parameter(Mandatory)][string]$Saida, [int]$J = 4)
$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$ws = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$base = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $ws 'target' }
$antes = $env:CARGO_TARGET_DIR, $env:CARGO_ENCODED_RUSTFLAGS
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
# a última regra que casa é a que vale: da mais geral para a mais específica
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$base=target",
    "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$ws=vblank") -join [char]0x1f
$env:CARGO_TARGET_DIR = Join-Path $base 'dist'   # separado: estas flags recompilam tudo
Push-Location $ws
try { cargo build -j $J --release --locked -p vblank-launcher; if ($LASTEXITCODE) { throw 'a compilação falhou' } }
finally { Pop-Location; $exe = Join-Path $env:CARGO_TARGET_DIR 'release\vblank-launcher.exe'; $env:CARGO_TARGET_DIR, $env:CARGO_ENCODED_RUSTFLAGS = $antes }

$txt = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($exe))
$utf16 = $txt.Replace("`0", '')
$raizProjeto = Split-Path (Split-Path $ws)
foreach ($ruim in $env:USERPROFILE, $raizProjeto, "\Users\$env:USERNAME", $env:COMPUTERNAME) {
    foreach ($v in $ruim, $ruim.Replace('\', '/'), $ruim.Replace('\', '\\')) {
        foreach ($t in $txt, $utf16) {
            $i = $t.IndexOf($v, [StringComparison]::OrdinalIgnoreCase)
            if ($i -ge 0) { throw "o exe contém '$v': $($t.Substring([math]::Max(0, $i - 40), 160) -replace '[^\x20-\x7e]', '.')" }
        }
    }
}
New-Item -ItemType Directory -Force $Saida | Out-Null
$dst = Join-Path $Saida 'vblank.lab.exe'
Copy-Item $exe $dst -Force
"{0}  {1:N1} MB  sha256 {2}" -f $dst, ((Get-Item $dst).Length / 1MB), (Get-FileHash $dst -Algorithm SHA256).Hash.ToLower()
