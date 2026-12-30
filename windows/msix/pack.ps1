# Packs the folder scripts/windows-msix.sh made as an MSIX, on Windows:
#
#   powershell -ExecutionPolicy Bypass -File pack.ps1
#
# Leaves Mirador-Mail-<version>-<x64 or arm64>.msix beside itself for each kind of processor
# there is a package-... folder for, and with both a Mirador-Mail-<version>.msixbundle that has
# the two. All unsigned: the bundle (or the one package) is what is uploaded to the Microsoft
# Store, which signs it. install-test.ps1 is for trying it on a PC before that.
# Changes nothing outside its own folder and needs no administrator.
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$work = Join-Path $here 'work'
[void](New-Item -ItemType Directory -Force $work)

function Invoke-Tool([string]$name, [string[]]$arguments) {
    $ErrorActionPreference = 'Continue'
    $said = & (Join-Path $here "tools\$name") @arguments 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { throw "$name failed ($LASTEXITCODE):`n$said" }
}

# How pictures are named for the sizes and scales they are for. One file for all of them: a
# package that is not split up has no others to look in.
$config = Join-Path $work 'priconfig.xml'
Invoke-Tool 'makepri.exe' @('createconfig', '/cf', $config, '/dq', 'en-US', '/pv', '10.0.0', '/o')
[xml]$settings = Get-Content -Raw $config
$settings.SelectNodes('//packaging') | ForEach-Object { [void]$_.ParentNode.RemoveChild($_) }
$settings.Save($config)

$packed = @()
foreach ($package in Get-ChildItem $here -Directory -Filter 'package-*') {
    [xml]$manifest = Get-Content -Raw (Join-Path $package.FullName 'AppxManifest.xml')
    $identity = $manifest.Package.Identity
    $resources = Join-Path $work 'resources.pri'
    Invoke-Tool 'makepri.exe' @('new', '/pr', $package.FullName, '/cf', $config, '/mn', (Join-Path $package.FullName 'AppxManifest.xml'), '/of', $resources, '/o')
    Copy-Item -Force $resources (Join-Path $package.FullName 'resources.pri')
    $file = Join-Path $here "Mirador-Mail-$($identity.Version)-$($identity.ProcessorArchitecture).msix"
    Invoke-Tool 'makeappx.exe' @('pack', '/o', '/h', 'SHA256', '/d', $package.FullName, '/p', $file)
    $packed += [pscustomobject]@{ File = $file; Version = $identity.Version }
}
if (-not $packed) { throw 'There is no package-... folder here: run scripts/windows-msix.sh first.' }

if ($packed.Count -gt 1) {
    if (@($packed.Version | Sort-Object -Unique).Count -gt 1) { throw 'The packages are of different versions.' }
    $list = Join-Path $work 'bundle.txt'
    @('[Files]') + ($packed | ForEach-Object { "`"$($_.File)`" `"$(Split-Path -Leaf $_.File)`"" }) | Set-Content -Encoding UTF8 $list
    $bundle = Join-Path $here "Mirador-Mail-$($packed[0].Version).msixbundle"
    Invoke-Tool 'makeappx.exe' @('bundle', '/o', '/bv', $packed[0].Version, '/f', $list, '/p', $bundle)
}
Get-ChildItem $here -File | Where-Object { $_.Name -like 'Mirador-Mail-*' } | Select-Object Length, Name | Format-Table -AutoSize
