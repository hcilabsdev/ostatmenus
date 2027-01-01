$ErrorActionPreference = 'Stop'
$toolsDir = "$(Split-Path -parent $MyInvocation.MyCommand.Definition)"
$isArm64  = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq [System.Runtime.InteropServices.Architecture]::Arm64

$url      = if ($isArm64) {
  'https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.3/OpenStatMenus-v0.3.3-windows-arm64.exe'
} else {
  'https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.3/OpenStatMenus-v0.3.3-windows-x64.exe'
}
$checksum = if ($isArm64) {
  '22138ce6b989083507a249352b02e74e80218ad8e5d7a48b64b33708aac8ec0e'
} else {
  '6b226ecd7eb60dcc1a3cc3f1620cfacaacdfddef88ea3f7f39f69481164f70b4'
}

$exePath = Join-Path $toolsDir 'ostatmenus.exe'
Get-ChocolateyWebFile -PackageName 'openstatmenus' -FileFullPath $exePath -Url $url -Checksum $checksum -ChecksumType 'sha256'
Install-BinFile -Name 'ostatmenus' -Path $exePath

# Register automatic login startup for the current user
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
if (-not (Test-Path $runKey)) { New-Item -Path $runKey -Force | Out-Null }
Set-ItemProperty -Path $runKey -Name 'OStatMenus' -Value "`"$exePath`"" -Force
