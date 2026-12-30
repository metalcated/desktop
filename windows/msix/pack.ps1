# Packs the folder scripts/windows-msix.sh made as an MSIX, on Windows:
#
#   powershell -ExecutionPolicy Bypass -File pack.ps1
#
# Leaves Mirador-Mail-<version>.msix beside itself, unsigned: that is what is uploaded to the
# Microsoft Store, which signs it. install-test.ps1 is for trying it on a PC before that.
# Changes nothing outside its own folder and needs no administrator.
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$package = Join-Path $here 'package'
$work = Join-Path $here 'work'
[void](New-Item -ItemType Directory -Force $work)

function Invoke-Tool([string]$name, [string[]]$arguments) {
    $ErrorActionPreference = 'Continue'
    $said = & (Join-Path $here "tools\$name") @arguments 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { throw "$name failed ($LASTEXITCODE):`n$said" }
}

# Which picture is for which size and scale, as Windows looks them up.
$config = Join-Path $work 'priconfig.xml'
$resources = Join-Path $work 'resources.pri'
Invoke-Tool 'makepri.exe' @('createconfig', '/cf', $config, '/dq', 'en-US', '/pv', '10.0.0', '/o')
# One file for every size: a package that is not split up has no others to look in.
[xml]$settings = Get-Content -Raw $config
$settings.SelectNodes('//packaging') | ForEach-Object { [void]$_.ParentNode.RemoveChild($_) }
$settings.Save($config)
Invoke-Tool 'makepri.exe' @('new', '/pr', $package, '/cf', $config, '/mn', (Join-Path $package 'AppxManifest.xml'), '/of', $resources, '/o')
Copy-Item -Force $resources (Join-Path $package 'resources.pri')

[xml]$manifest = Get-Content -Raw (Join-Path $package 'AppxManifest.xml')
$file = Join-Path $here "Mirador-Mail-$($manifest.Package.Identity.Version).msix"
Invoke-Tool 'makeappx.exe' @('pack', '/o', '/h', 'SHA256', '/d', $package, '/p', $file)
Get-Item $file | Select-Object Length, FullName | Format-List
