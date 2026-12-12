# Tira print da janela de um processo (para conferir o exe de verdade, não só o modo demonstração).
#   .\print-janela.ps1 -Processo <id> -Saida <arquivo.png>
param([Parameter(Mandatory)][int]$Processo, [Parameter(Mandatory)][string]$Saida, [IntPtr]$Janela)
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Jan {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int s);
}
'@
$p = Get-Process -Id $Processo
$h = $Janela ? $Janela : $p.MainWindowHandle
if ($h -eq [IntPtr]::Zero) { throw 'sem janela' }

$r = New-Object Jan+R
if ([Jan]::DwmGetWindowAttribute($h, 9, [ref]$r, 16) -ne 0) { [Jan]::GetWindowRect($h, [ref]$r) | Out-Null }
$w = $r.Rt - $r.L; $a = $r.B - $r.T
$bmp = New-Object Drawing.Bitmap $w, $a
# PrintWindow com PW_RENDERFULLCONTENT: só a janela do launcher, mesmo atrás de outras (nunca pega o resto da tela)
[Jan]::GetWindowRect($h, [ref]$r) | Out-Null; $w = $r.Rt - $r.L; $a = $r.B - $r.T; $bmp = New-Object Drawing.Bitmap $w, $a
$g = [Drawing.Graphics]::FromImage($bmp); $dc = $g.GetHdc(); [Jan]::PrintWindow($h, $dc, 2) | Out-Null; $g.ReleaseHdc($dc); $g.Dispose()
$bmp.Save($Saida, [Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
"print: $Saida ($w x $a)"

