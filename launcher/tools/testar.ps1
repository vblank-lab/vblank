# Roda todos os testes do launcher (núcleo + ponta a ponta).
#   .\tools\testar.ps1
$ErrorActionPreference = 'Stop'
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
Push-Location (Join-Path $PSScriptRoot '..')
try {
    cargo build -q -p larp-falso; if ($LASTEXITCODE) { throw 'larp-falso' }
    cargo test -p vblank-core -- --test-threads 4; if ($LASTEXITCODE) { throw 'testes falharam' }
} finally { Pop-Location }
