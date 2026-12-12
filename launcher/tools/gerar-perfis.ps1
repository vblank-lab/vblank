# Gera launcher\dados\perfis.json a partir das listas env-*.txt da bancada (cópias, somente leitura).
#   .\gerar-perfis.ps1 -Origem <pasta com env-config1.txt, env-config2-rt.txt, env-config2-medio.txt, env-config2-max.txt>
# Regras aplicadas (estudo\OBJETIVO-CONFIGS.md):
#   - frame generation desligada em todos os perfis (o launcher também força);
#   - ray tracing nunca desligado inteiro (o teste do core confere);
#   - variáveis só de medição da bancada saem (MEM_LOG, GPU_PASS_TIMES, HOST_LOG_MS);
#   - FSR 4 com nitidez 0 em todos (a leve aprovada usa; sem FSR 4 na placa, o launcher troca para 3).
param([Parameter(Mandatory)][string]$Origem, [string]$Saida = (Join-Path $PSScriptRoot '..\dados\perfis.json'))
$ErrorActionPreference = 'Stop'
$medicao = 'LARP_MEM_LOG', 'LARP_GPU_PASS_TIMES', 'LARP_HOST_LOG_MS'
function Ler($n) {
    $h = [ordered]@{}
    foreach ($kv in ((Get-Content (Join-Path $Origem $n) -Raw).Trim() -split ';' | ? { $_ -match '=' })) {
        $k, $v = $kv -split '=', 2; $k = $k.Trim()
        if ($medicao -notcontains $k) { $h[$k] = $v.Trim() }
    }
    $h.Remove('LARP_FRAME_GENERATION') # o launcher nunca força a geração de quadros (trava a linha do menu do jogo)
    $h['LARP_FRAME_RATE'] = '30'
    $h['LARP_FSR_VERSION'] = '4'
    $h['LARP_SHARPENING'] = '0'
    $h
}
$fontes = [ordered]@{ fiel = 'env-config1.txt'; leve = 'env-config2-rt.txt'; media = 'env-config2-medio.txt'; maxima = 'env-config2-max.txt' }
$todos = [ordered]@{}; foreach ($id in $fontes.Keys) { $todos[$id] = Ler $fontes[$id] }
# decisão do projeto em 12/12/2026, depois de 91 minutos jogando assim: a Leve usa o FSR 4 em quality
$todos['leve']['LARP_UPSCALER_SCALE'] = 'quality'
# comum = pares iguais em todos os perfis
$comum = [ordered]@{}
foreach ($k in $todos['fiel'].Keys) {
    $v = $todos['fiel'][$k]
    if (@($todos.Values | ? { $_.Contains($k) -and $_[$k] -eq $v }).Count -eq $todos.Count) { $comum[$k] = $v }
}
# do launch.ps1 oficial do larp (fixos)
# a V124t/u já traz a correção do vidro no próprio larp: a variável de contorno sai do comum (e de qualquer perfil)
$comum.Remove('LARP_AMD_GLASS_PREPASS')
$comum['LARP_DS_TRIGGERS'] = '1'; $comum['LARP_PROMPTS'] = 'auto'; $comum['LARP_TRAINER'] = '1'
$perfis = foreach ($id in $todos.Keys) {
    $env = [ordered]@{}; foreach ($k in $todos[$id].Keys) { if (-not $comum.Contains($k)) { $env[$k] = $todos[$id][$k] } }
    [ordered]@{ id = $id; origem = $fontes[$id]; env = $env }
}
$doc = [ordered]@{
    esquema    = 1
    versao     = (Get-Date -Format 'yyyy-MM-dd')
    nota       = 'Perfis = variáveis de ambiente do larp. fiel = config1 (1:1, mantém o ray tracing do console); leve = config2 (misto: ray tracing só onde aparece; placa sem ray tracing usa só truques, o programa escolhe pela placa); media/maxima ficam guardadas, fora da tela. Frame generation desligada; ray tracing nunca desligado inteiro.'
    # vira $true só na build que traz o menu de mods dentro do jogo; até lá o launcher não mostra a apresentação dele
    menu_de_mods = $false
    lancamento = [ordered]@{ exe = 'bin/larp.exe'; args = @('run', '{jogo_exe}', '--execute', '--console', 'series-s', '--', '-skipToIIS')
        # o options.ini da bancada (placa de 8 GB) usa stream_budget = 2500
        pouca_vram = [ordered]@{ abaixo_de_mb = 11500; args = @('--stream-budget', '2500') } }
    sem_fsr4   = [ordered]@{ LARP_FSR_VERSION = '3' }
    comum      = $comum
    perfis     = @($perfis)
}
$json = $doc | ConvertTo-Json -Depth 6
[IO.File]::WriteAllText((Resolve-Path -LiteralPath (Split-Path $Saida)).Path + '\' + (Split-Path $Saida -Leaf), $json + "`n", (New-Object Text.UTF8Encoding $false))
"gerado: $Saida"
