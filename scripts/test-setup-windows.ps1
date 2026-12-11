# Prueba del instalador en Windows, sin ventana: instala, comprueba lo que quedó en el equipo y desinstala
# dejando los mundos y, otra vez, mandándolos a la papelera. La corre GitHub Actions; en un equipo con el
# launcher instalado NO usarla: lo quita.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'solo para GitHub Actions' }
$brand = Get-Content brand.json -Raw | ConvertFrom-Json
$id = (Get-Content apps/launcher/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).identifier
$dir = "$env:LOCALAPPDATA\Programs\$($brand.name)"
$exe = "$dir\$($brand.name).exe"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\$($brand.name).lnk"
$desk = Join-Path ([Environment]::GetFolderPath('Desktop')) "$($brand.name).lnk"
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$id"
$data = "$env:APPDATA\$id"
$world = "$data\instances\serie\minecraft\saves\mundo\level.dat"

function Check($what, $ok) { if (-not $ok) { throw "✗ $what" }; Write-Host "✓ $what" }
function Wait-Until($sb) { $end = (Get-Date).AddSeconds(60); while (-not (& $sb)) { if ((Get-Date) -gt $end) { return $false }; Start-Sleep -Milliseconds 500 }; $true }
function Install {
  $p = Start-Process target\release\launcher-setup.exe '--silent' -Wait -PassThru
  Check 'el instalador termina bien' ($p.ExitCode -eq 0)
  foreach ($f in @($exe, "$dir\install.json", "$dir\uninstall.exe", $menu, $desk)) { Check "existe $f" (Test-Path $f) }
  Check 'el programa es el compilado' ((Get-FileHash $exe).Hash -eq (Get-FileHash target\release\launcher-app.exe).Hash)
  $reg = Get-ItemProperty $key
  Check 'está en Aplicaciones instaladas' ($reg.DisplayName -eq $brand.name -and $reg.DisplayVersion -and $reg.UninstallString -like '*--uninstall*')
}
function Uninstall($arguments) {
  # Se relanza desde una copia temporal: hay que esperar a que esa termine.
  Start-Process "$dir\uninstall.exe" $arguments -Wait
  Check 'se quita la carpeta del programa' (Wait-Until { -not (Test-Path $dir) })
  foreach ($f in @($menu, $desk, $key, "$data\accounts.json")) { Check "ya no está $f" (-not (Test-Path $f)) }
  Check 'no queda nada en la carpeta temporal' (Wait-Until { -not (Get-ChildItem $env:TEMP -Filter "$($brand.slug)-*") })
}
function Use-App {
  New-Item (Split-Path $world), "$data\versions" -ItemType Directory -Force | Out-Null
  foreach ($f in @($world, "$data\accounts.json", "$data\versions\x")) { Set-Content $f 'x' }
}

Install; Use-App
Uninstall @('--uninstall', '--silent')
Check 'los mundos quedan' (Test-Path $world)

Install; Use-App
Uninstall @('--uninstall', '--silent', '--remove-data')
Check 'no queda la carpeta de datos' (-not (Test-Path "$data\instances") -and -not (Test-Path "$data\versions"))
$bin = (New-Object -ComObject Shell.Application).Namespace(0xA)
Check 'los mundos están en la papelera' (@($bin.Items() | Where-Object Name -eq 'instances').Count -ge 1)
