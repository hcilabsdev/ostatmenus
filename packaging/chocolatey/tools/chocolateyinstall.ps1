$ErrorActionPreference = 'Stop'
$toolsDir = "$(Split-Path -parent $MyInvocation.MyCommand.Definition)"
$isArm64  = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq [System.Runtime.InteropServices.Architecture]::Arm64

$url      = if ($isArm64) {
  'https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.2/OpenStatMenus-v0.3.2-windows-arm64.exe'
} else {
  'https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.2/OpenStatMenus-v0.3.2-windows-x64.exe'
}
$checksum = if ($isArm64) {
  '1ae4c992d21accc7c6b89959891c91284e1adbde464f168715b71e7173a23d81'
} else {
  '35a34d29f2750918ca90a981bb8b4acc6f3c4fb54a9edb05f83285ffd83e3a66'
}

$exePath = Join-Path $toolsDir 'ostatmenus.exe'
Get-ChocolateyWebFile -PackageName 'openstatmenus' -FileFullPath $exePath -Url $url -Checksum $checksum -ChecksumType 'sha256'
Install-BinFile -Name 'ostatmenus' -Path $exePath
