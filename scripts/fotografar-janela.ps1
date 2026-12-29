# Fotografa a janela no Windows como ela aparece na tela (com a barra de título e o Mica) e escreve as imagens em base64 no
# registro, para conferir a aparência sem um computador com Windows. Uso: fotografar-janela.ps1 <fce.exe> <pasta de saída>
param([string]$exe, [string]$saida)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $saida | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "resolução: $_" }
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" EnableTransparency 1
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool GetWindowRect(System.IntPtr h, int[] r); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr h); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
[W.U]::SetProcessDPIAware() | Out-Null
"Windows: $([Environment]::OSVersion.Version); tela: $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds)"
# a cor azul de fábrica e um papel de parede forte, para ver o destaque e o Mica
New-Item "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent" -Force | Out-Null
Set-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent" AccentPalette ([byte[]](0x99,0xeb,0xff,0,0x4c,0xc2,0xff,0,0,0x91,0xf8,0,0,0x78,0xd4,0,0,0x67,0xc0,0,0,0x3e,0x92,0,0,0x1a,0x68,0,0xf7,0x63,0x0c,0)) -Type Binary
$casos = [ordered]@{
  "viga" = "modulo=viga;tema=claro;mica=1"; "pilar" = "modulo=pil;tema=claro;mica=1"; "bloco-3d" = "modulo=blo;aba=3d;tema=claro;mica=1"
  "laje-3d" = "modulo=laj;aba=3d;tema=claro;mica=1"; "pilar-escuro" = "modulo=pil;tema=escuro;mica=1"
}
foreach ($nome in $casos.Keys) {
  $env:FCE_CAPTURA = "-"; $env:FCE_PREPARO = $casos[$nome]
  $p = Start-Process -FilePath $exe -PassThru -RedirectStandardOutput "$saida/$nome.txt"
  Start-Sleep 4
  $p.Refresh()
  if ($p.HasExited) { Write-Error "a janela fechou: $($p.ExitCode)" }
  [W.U]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
  Start-Sleep 1
  # passa o ponteiro pelas abas: só os botões se repintam, e o fundo tem de continuar certo
  1..3 | ForEach-Object { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point (200 * $_), 60; Start-Sleep -Milliseconds 250 }
  $r = New-Object int[] 4
  [W.U]::GetWindowRect($p.MainWindowHandle, $r) | Out-Null
  $b = New-Object System.Drawing.Bitmap ($r[2] - $r[0]), ($r[3] - $r[1])
  $g = [System.Drawing.Graphics]::FromImage($b)
  $g.CopyFromScreen($r[0], $r[1], 0, 0, $b.Size)
  $b.Save("$saida/$nome.png")
  Stop-Process -Id $p.Id
  "$nome $(Get-Content "$saida/$nome.txt")"
  "IMAGEM $nome"
  [Convert]::ToBase64String([IO.File]::ReadAllBytes("$saida/$nome.png"), "InsertLineBreaks")
  "FIM $nome"
}
