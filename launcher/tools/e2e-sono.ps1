# O launcher sai do caminho com o jogo na tela (sono.rs): mede memória, placa e CPU e testa os casos ruins.
# Usa a pasta que o e2e-janela.ps1 deixou em <Temp>\e2e; rode aquele antes.
#   .\tools\e2e-sono.ps1 -Temp <pasta temporária> [-Exe <outro exe de teste, para comparar>] [-SoMedir]
param([Parameter(Mandatory)][string]$Temp, [string]$Exe, [switch]$SoMedir, [int]$Porta = 4391)
$ErrorActionPreference = 'Stop'
$e = Join-Path $Temp 'e2e'; $raiz = "$e\vblank.lab"; $saves = "$raiz\saves"; $log = "$raiz\logs\launcher.log"
$exeApp = "$e\sono\vblank.lab.exe"
if (-not $Exe) { $Exe = Join-Path $Temp 'target-dev\release\vblank-launcher.exe' }
New-Item -ItemType Directory -Force "$e\sono" | Out-Null
Copy-Item $Exe $exeApp -Force
Copy-Item "$e\area-de-trabalho\vblank.lab.fonte.txt" "$e\sono" -Force
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class J {
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  delegate bool D(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(D d, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  // minimizada, a MainWindowHandle do .NET troca para uma janela interna do tao: procura pela classe
  public static IntPtr Do(uint pid) {
    IntPtr r = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var c = new StringBuilder(64); GetClassNameW(h, c, 64);
      if (p == pid && c.ToString() == "Tauri Window") { r = h; return false; } return true; }, IntPtr.Zero);
    return r;
  }
}
'@
$ok = $true
function Passo($m) { "[sono] $m" }
function Falha($m) { "FALHA: $m"; $script:ok = $false }
function Espera($seg, [scriptblock]$c) { $t = Get-Date; while (-not (& $c)) { if (((Get-Date) - $t).TotalSeconds -gt $seg) { return $false }; Start-Sleep -Milliseconds 150 }; $true }
function Launcher { Get-Process vblank.lab -EA 0 | ? { $_.Path -eq $exeApp } | ? { [J]::Do($_.Id) -ne 0 } | Select -First 1 }
function Janela { $l = Launcher; if ($l) { [J]::Do($l.Id) } else { [IntPtr]::Zero } }
# nada é apagado: o que sobrou do caso anterior vai para <e2e>\antigos\<n>
$nCaso = 0; $rodada = Get-Date -Format HHmmss
function Guarda($arqs) { $script:nCaso++; $d = New-Item -ItemType Directory -Force "$e\antigos\$rodada-$nCaso"; Get-Item $arqs -EA 0 | Move-Item -Destination $d }
function Fecha { Get-Process vblank.lab, larp -EA 0 | ? { $_.Path -like "$e*" } | Stop-Process -Force -EA 0; Start-Sleep 1; Guarda @($log, "$saves\larp-falso-*") }
function Linhas($m) { @(Get-Content $log -EA 0 | ? { $_ -match $m }).Count }
function Jogo { Get-Process larp -EA 0 | ? { $_.Path -like "$raiz*" } | Select -First 1 }
function Print($n) { $l = Launcher; if ($l) { & (Join-Path $PSScriptRoot 'print-janela.ps1') -Processo $l.Id -Janela (Janela) -Saida "$e\sono-$n.png" | Out-Null } }
function Abre($seg, $codigo, $shaders, [switch]$SemJogar) {
    Set-Content "$saves\larp-falso-janela" "$seg $codigo $shaders"
    if ($SemJogar) { Remove-Item env:VBLANK_AUTOJOGAR -EA 0 } else { $env:VBLANK_AUTOJOGAR = '1' }
    Start-Process $exeApp
}
# o launcher e os processos do WebView2 dele
function Familia {
    $todos = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
    $ids = [Collections.Generic.List[uint32]]@((Launcher).Id); $n = 0
    while ($n -lt $ids.Count) { $todos | ? { $_.ParentProcessId -eq $ids[$n] -and $_.Name -eq 'msedgewebview2.exe' } | % { $ids.Add($_.ProcessId) }; $n++ }
    $ids
}
function Medir($nome) {
    $ids = Familia
    $re = '^pid_(' + ($ids -join '|') + ')_'
    $cpu0 = (Get-Process -Id $ids -EA 0 | % { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum; $t = Get-Date; $gpu = 0
    1..8 | % {
        $gpu += (Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine | ? Name -Match $re | Measure-Object UtilizationPercentage -Sum).Sum
        Start-Sleep 1
    }
    $ps = Get-Process -Id $ids -EA 0
    $cpu = (($ps | % { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum - $cpu0) / ((Get-Date) - $t).TotalMilliseconds * 100
    $mem = Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory | ? Name -Match $re
    $wsp = Get-CimInstance Win32_PerfRawData_PerfProc_Process | ? { $ids -contains $_.IDProcess } | Measure-Object WorkingSetPrivate -Sum
    $mb = { param($b) [math]::Round($b / 1MB) }
    [pscustomobject]@{ momento = $nome; processos = $ids.Count; ram_ws = & $mb ($ps | Measure-Object WorkingSet64 -Sum).Sum; ram_ws_privado = & $mb $wsp.Sum
        privado = & $mb ($ps | Measure-Object PrivateMemorySize64 -Sum).Sum; vram_dedicada = & $mb ($mem | Measure-Object DedicatedUsage -Sum).Sum
        gpu_compartilhada = & $mb ($mem | Measure-Object SharedUsage -Sum).Sum; cpu_pct_1nucleo = [math]::Round($cpu, 2); gpu_pct = [math]::Round($gpu / 8, 2) }
}
function FocoLimpo($quem) {
    # depois de ganhar a frente, o jogo só pode perdê-la se a pessoa mexer no PC
    $f = @(Get-Content "$saves\larp-falso-foco.txt" -EA 0)
    if ($f -match 'mexeram') { Falha "$quem`: mexeram na janela do jogo" }
    if (-not ($f -match ' 1$')) { Passo "$quem`: o jogo nunca ficou na frente (foco não conferido)" }
    elseif ($f -match ' 0$') { Falha "$quem`: o jogo perdeu o foco ($($f -join '; '))" } else { Passo "$quem`: o jogo manteve o foco" }
}

$node = Start-Process node -ArgumentList (Join-Path $PSScriptRoot 'servir-ui.mjs'), $Porta, "$e\srv" -PassThru -WindowStyle Hidden
try {
    $env:VBLANK_HOME = "$e\home"; $env:VBLANK_DEV_PUBKEY = (Get-Content "$e\teste.pub.b64" -Raw).Trim()
    Fecha
    Passo 'medindo: aberto, jogo na tela e de volta'
    Abre 75 0
    if (-not (Espera 120 { Jogo })) { throw 'o jogo não abriu' }
    if ($SoMedir) { Start-Sleep 5 } elseif (-not (Espera 15 { (Linhas 'launcher suspenso') -eq 1 })) { Falha 'não suspendeu' }
    if (-not $SoMedir) { if (-not [J]::IsIconic((Janela))) { Falha 'não minimizou' }; if (-not [J]::IsWindowVisible((Janela))) { Falha 'sumiu da barra de tarefas' } }
    Start-Sleep 5
    $m = @(Medir 'jogo na tela'); Start-Sleep 25; $m += Medir 'jogo na tela, +45 s'
    if (-not (Espera 90 { -not (Jogo) })) { throw 'o jogo não fechou' }
    FocoLimpo 'partida normal'
    Start-Sleep 5
    if ([J]::IsIconic((Janela))) { Falha 'não voltou depois do jogo' }
    Print 'voltou'
    $m += Medir 'de volta'
    Fecha; Abre 5 0 -SemJogar; Start-Sleep 9
    $m = @(Medir 'aberto, sem jogo') + $m
    Start-Sleep 14; $m += Medir 'sem jogo, parado há 30 s'
    [J]::ShowWindowAsync((Janela), 6) | Out-Null; Start-Sleep 2; $m += Medir 'sem jogo, minimizado'
    [J]::ShowWindowAsync((Janela), 9) | Out-Null; Start-Sleep 2; Print 'minimizado-e-de-volta'
    $m | Format-Table -AutoSize | Out-String -Width 200
    if ($SoMedir) { return }

    Passo 'jogo que fecha em 2 s'
    Fecha; Abre 2 0
    if (-not (Espera 120 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    Start-Sleep 5
    if ([J]::IsIconic((Janela))) { Falha 'ficou minimizado' }
    Print '2s'

    Passo 'jogo que cai (código 3) com o launcher suspenso'
    Fecha; Abre 12 3
    if (-not (Espera 120 { (Linhas 'launcher suspenso') -eq 1 })) { Falha 'não suspendeu' }
    if (-not (Espera 120 { (Linhas 'jogo fechou \(código 3\)') -eq 1 })) { Falha 'não viu a queda' }
    Start-Sleep 4
    if ([J]::IsIconic((Janela))) { Falha 'ficou minimizado' }
    Print 'caiu'

    Passo 'reaberto no meio (segunda cópia do exe), minimizado de novo e maximizado'
    Fecha; Abre 40 0
    if (-not (Espera 120 { (Linhas 'launcher suspenso') -eq 1 })) { Falha 'não suspendeu' }
    Start-Process $exeApp
    if (-not (Espera 8 { -not [J]::IsIconic((Janela)) })) { Falha 'a segunda cópia não acordou o launcher' }
    Start-Sleep 3; Print 'reaberto-no-meio'
    if ([J]::IsIconic((Janela))) { Falha 'minimizou sozinho depois de a pessoa reabrir' }
    [J]::ShowWindowAsync((Janela), 3) | Out-Null; Start-Sleep 1
    [J]::ShowWindowAsync((Janela), 6) | Out-Null
    if (-not (Espera 8 { (Linhas 'launcher suspenso') -eq 2 })) { Falha 'não dormiu de novo ao minimizar' }
    if (-not (Espera 50 { -not (Jogo) })) { Falha 'o jogo não fechou' }
    Start-Sleep 4
    if ([J]::IsIconic((Janela))) { Falha 'ficou minimizado' }
    if (-not [J]::IsZoomed((Janela))) { Falha 'voltou sem estar maximizado' }
    Print 'depois-de-reaberto'

    foreach ($alvo in 'renderer', 'navegador') {
        Passo "WebView2 cai ($alvo) com o launcher suspenso, e o jogo fecha com erro"
        Fecha; Abre 40 3
        if (-not (Espera 120 { (Linhas 'launcher suspenso') -eq 1 })) { Falha 'não suspendeu' }
        $ids = Familia
        $fam = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | ? { $ids -contains $_.ProcessId }
        $matar = if ($alvo -eq 'renderer') { $fam | ? CommandLine -Match '--type=renderer' } else { $fam | ? CommandLine -NotMatch '--type=' }
        $matar | % { Stop-Process -Id $_.ProcessId -Force }
        if (-not (Espera 6 { (Linhas 'o WebView2 caiu') -ge 1 })) { Falha 'não percebeu a queda do WebView2' }
        if (-not (Jogo)) { Falha 'o jogo fechou junto' }
        if (-not [J]::IsIconic((Janela))) { Falha 'apareceu por cima do jogo' }
        if (-not (Espera 60 { (Linhas 'jogo fechou \(código 3\)') -eq 1 })) { Falha 'a vigilância parou' }
        FocoLimpo "queda do $alvo"
        Start-Sleep 7
        if (-not (Launcher) -or [J]::IsIconic((Janela))) { Falha 'não voltou' }
        Print "webview-$alvo"
    }

    Passo 'primeira vez: 20 s montando shaders dentro do jogo, com a contagem no launcher'
    Fecha
    Guarda @("$raiz\cache\created-pipelines.bin", "$raiz\cache\.vblank-aquecido")
    Abre 34 0 20
    if (-not (Espera 120 { Jogo })) { Falha 'o jogo não abriu' }
    Start-Sleep 17
    if ([J]::IsIconic((Janela))) { Falha 'minimizou no meio dos shaders' }
    Print 'primeira-vez'
    if (-not (Espera 10 { (Linhas 'launcher suspenso') -eq 1 })) { Falha 'não suspendeu quando os shaders acabaram' }
    if (-not (Espera 120 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    if (Test-Path "$raiz\cache\.vblank-aquecido\0.1.1-e2e__leve") { Falha 'deu por pronto um preparo curto' }
    if (-not (Test-Path "$raiz\cache\.vblank-aquecido\0.1.1-e2e__leve.parcial")) { Falha 'não anotou que o preparo começou' }
    Set-Content "$raiz\cache\created-pipelines.bin" 'VICPSOS1'
    Fecha; Abre 5 0 -SemJogar; Start-Sleep 6; Print 'continua'   # o aviso "Continua de onde parou"
    Set-Content "$raiz\cache\.vblank-aquecido\0.1.1-e2e__leve" 'ok'

    Passo 'driver novo desde o último preparo: prepara de novo, com o motivo na tela'
    $marca = "$raiz\cache\.vblank-aquecido\0.1.1-e2e__leve"
    Fecha; Guarda @("$marca.parcial"); Set-Content $marca "ok`n1002:FFFF 1.0.0.1"; Abre 5 0 -SemJogar; Start-Sleep 6; Print 'placa-nova'
    Fecha; Set-Content "$saves\larp-falso-frio" ''; Abre 6 0
    if (-not (Espera 120 { (Linhas 'shaders Aquecer, motivo Placa') -eq 1 })) { Falha 'não percebeu a placa nova' }
    Start-Sleep 4; Print 'refazendo'
    if (-not (Espera 60 { (Linhas 'aquecimento de shaders terminou \(ok: true\)') -eq 1 })) { Falha 'o preparo não terminou' }
    $agora = @(Get-Content $marca)[1]
    if ($agora -notmatch '^[0-9A-F]{4}:[0-9A-F]{4} \d+\.\d+\.\d+\.\d+$' -or $agora -match 'FFFF') { Falha "não guardou a placa de agora ($agora)" }
    if (-not (Espera 60 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    Set-Content $marca "ok`n$($agora.Split(' ')[0]) 1.0.0.1"
    Fecha; Set-Content "$saves\larp-falso-frio" ''; Abre 5 0
    if (-not (Espera 120 { (Linhas 'shaders Aquecer, motivo Driver') -eq 1 })) { Falha 'não percebeu o driver novo' }
    if (-not (Espera 60 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    Fecha; Abre 5 0
    if (-not (Espera 120 { (Linhas 'shaders Pronto, motivo Nenhum') -eq 1 })) { Falha 'preparou de novo sem nada ter mudado' }
    if (-not (Espera 60 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    # só o driver sem cache (patch 405), em outra build: sem motivo do launcher, quem avisa é o jogo
    Fecha; Guarda @($marca); Set-Content "$saves\larp-falso-frio" ''; Abre 5 0
    if (-not (Espera 120 { (Linhas 'shaders Aquecer, motivo Nenhum') -eq 1 })) { Falha 'deu motivo sem nada ter mudado' }
    if (-not (Espera 20 { (Linhas 'o driver perdeu o cache') -eq 1 })) { Falha 'não leu a linha do patch 405' }
    Start-Sleep 2; Print 'cache-perdido'
    if (-not (Espera 60 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }

    Passo 'o jogo abre em outra placa, e depois na certa'
    Fecha; Set-Content "$saves\larp-falso-placa" 'AMD Radeon(TM) 780M'; Abre 6 0
    if (-not (Espera 120 { (Linhas 'o jogo abriu em outra placa: AMD Radeon\(TM\) 780M ') -eq 1 })) { Falha 'não percebeu a outra placa' }
    if (-not (Espera 60 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    Start-Sleep 5; Print 'outra-placa'
    $minha = (Get-Content $log | Select-String 'a tela mostrava (.+)\)$' | Select -Last 1).Matches.Groups[1].Value
    Fecha; Set-Content "$saves\larp-falso-placa" $minha; Abre 6 0
    if (-not (Espera 120 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    if (Linhas 'outra placa') { Falha 'disse outra placa sendo a mesma' }

    Passo 'jogo sem janela, gravando o save por 120 s; e o launcher fechado no meio'
    Fecha; Abre '6 0 0 120'
    if (-not (Espera 120 { (Get-Content "$saves\larp-falso-save.txt" -EA 0) -eq 'gravando' })) { Falha 'o jogo não chegou a gravar' }
    $pj = (Jogo).Id; $t = Get-Date; Start-Sleep 100
    if ((Jogo).Id -ne $pj) { Falha 'o jogo foi encerrado no meio do save' }
    if (Linhas 'jogo fechou') { Falha 'deu o jogo por fechado no meio do save' }
    if (-not (Espera 60 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    Passo "gravou por $([math]::Round(((Get-Date) - $t).TotalSeconds)) s até fechar sozinho"
    if ((Get-Content "$saves\larp-falso-save.txt") -ne 'inteiro') { Falha 'o save ficou pela metade' }
    Start-Sleep 4; if ([J]::IsIconic((Janela))) { Falha 'ficou minimizado' }
    Fecha; Guarda @("$saves\larp-falso-save.txt"); Abre '6 0 0 25'
    if (-not (Espera 120 { (Get-Content "$saves\larp-falso-save.txt" -EA 0) -eq 'gravando' })) { Falha 'o jogo não chegou a gravar' }
    $pj = (Jogo).Id; $l = (Launcher).Id; [J]::PostMessageW((Janela), 0x10, 0, 0) | Out-Null   # WM_CLOSE, como o X da janela
    if (-not (Espera 15 { -not (Get-Process -Id $l -EA 0) })) { Falha 'o launcher não fechou' }
    Start-Sleep 5
    if ((Jogo).Id -ne $pj) { Falha 'fechar o launcher encerrou o jogo' }
    if (-not (Espera 60 { -not (Jogo) })) { Falha 'o jogo não terminou' }
    if ((Get-Content "$saves\larp-falso-save.txt") -ne 'inteiro') { Falha 'fechar o launcher cortou o save' }

    Passo 'a pessoa está em outro programa quando o jogo fecha'
    Fecha; Abre 14 0
    if (-not (Espera 120 { (Linhas 'launcher suspenso') -eq 1 })) { Falha 'não suspendeu' }
    $o = New-Item -ItemType Directory -Force "$e\outro"; Set-Content "$o\larp-falso-janela" '25 0'
    $env:LARP_DATA_DIR = $o; $po = Start-Process (Join-Path $Temp 'target-dev\release\larp-falso.exe') -PassThru -RedirectStandardOutput "$o\saida.txt"; Remove-Item env:LARP_DATA_DIR
    if (-not (Espera 120 { (Linhas 'jogo fechou \(código 0\)') -eq 1 })) { Falha 'não viu o jogo fechar' }
    Start-Sleep 4
    if ([J]::IsIconic((Janela))) { Falha 'ficou minimizado' }
    Print 'outro-programa'
    $f = @(Get-Content "$o\larp-falso-foco.txt")
    if ($f -match ' 0$') { Falha "roubou o foco do outro programa ($($f -join '; '))" } elseif ($f -match ' 1$') { Passo 'o outro programa continuou na frente' } else { Falha 'o outro programa nunca ficou na frente: caso não testado' }
    Stop-Process -Id $po.Id -Force -EA 0
    '--- registro ---'; Get-Content $log
    if (-not $ok) { throw 'e2e-sono falhou' }
    'SONO OK'
} finally {
    Fecha
    Stop-Process -Id $node.Id -EA 0
    Remove-Item env:VBLANK_* -EA 0
}
