$ErrorActionPreference = 'Stop'
$toolsDir = "$(Split-Path -parent $MyInvocation.MyCommand.Definition)"
$isArm64  = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq [System.Runtime.InteropServices.Architecture]::Arm64

$url      = if ($isArm64) {
  'https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.3/OpenStatMenus-v0.3.3-windows-arm64.exe'
} else {
  'https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.3/OpenStatMenus-v0.3.3-windows-x64.exe'
}
$checksum = if ($isArm64) {
  'f3118c4cdb5a9c2892d9e214b3690ce2200e26793330e26ffa4ca340aef1a12b'
} else {
  '3e76ebe17f02a2d4268260fbf557a19d166e51132579d3d281280cea9a8a2ce4'
}

$exePath = Join-Path $toolsDir 'ostatmenus.exe'
Get-ChocolateyWebFile -PackageName 'openstatmenus' -FileFullPath $exePath -Url $url -Checksum $checksum -ChecksumType 'sha256'
Install-BinFile -Name 'ostatmenus' -Path $exePath
