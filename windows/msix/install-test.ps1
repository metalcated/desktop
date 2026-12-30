# Installs the MSIX pack.ps1 made on this PC, to try it before it is in the Microsoft Store.
# install-test.cmd starts it with a double click.
#
# Windows installs a package only when it trusts who signed it, and the Store has not signed
# this one. So this:
#   1. makes a certificate for testing, once. Its key stays in this Windows account and can't
#      be copied out of it.
#   2. signs a copy of the package with it.
#   3. asks Windows to trust that certificate for apps on this PC, once. Windows shows its
#      administrator prompt for that, and only for that.
#   4. installs the signed copy for this account.
#
# To take it all back: uninstall Mirador Mail in Settings, then run this with -Remove, which
# removes the certificate again (and asks for the administrator once more).
param([switch]$Remove, [string]$Trust, [string]$Distrust)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$name = 'Mirador test package'

# The two steps that need an administrator: this script starts itself again for them.
if ($Trust) {
    [void](Import-Certificate -FilePath $Trust -CertStoreLocation Cert:\LocalMachine\TrustedPeople)
    exit 0
}
if ($Distrust) {
    $kept = "Cert:\LocalMachine\TrustedPeople\$Distrust"
    if (Test-Path $kept) { Remove-Item $kept }
    exit 0
}
function Start-AsAdministrator([string]$option, [string]$value) {
    $arguments = "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" $option `"$value`""
    $done = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList $arguments
    if ($done.ExitCode -ne 0) { throw 'Windows did not change which certificates it trusts.' }
}

$folder = Get-ChildItem $here -Directory -Filter 'package-*' | Select-Object -First 1
if (-not $folder) { throw 'There is no package-... folder here: run scripts/windows-msix.sh first.' }
[xml]$manifest = Get-Content -Raw (Join-Path $folder.FullName 'AppxManifest.xml')
$identity = $manifest.Package.Identity
$certificate = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.FriendlyName -eq $name -and $_.Subject -eq $identity.Publisher -and $_.NotAfter -gt (Get-Date) } |
    Select-Object -First 1

if ($Remove) {
    if (-not $certificate) { 'There is no test certificate here.'; exit 0 }
    Start-AsAdministrator '-Distrust' $certificate.Thumbprint
    Remove-Item "Cert:\CurrentUser\My\$($certificate.Thumbprint)" -DeleteKey
    'The test certificate is removed.'
    exit 0
}

# The bundle of both kinds of processor, else the one package there is.
$package = @("Mirador-Mail-$($identity.Version).msixbundle", "Mirador-Mail-$($identity.Version)-$($identity.ProcessorArchitecture).msix") |
    ForEach-Object { Join-Path $here $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $package) { throw 'There is no package here yet: run pack.ps1 first.' }

if (-not $certificate) {
    $certificate = New-SelfSignedCertificate -Type Custom -KeyUsage DigitalSignature `
        -Subject $identity.Publisher -FriendlyName $name -NotAfter (Get-Date).AddYears(1) `
        -CertStoreLocation Cert:\CurrentUser\My -KeyExportPolicy NonExportable `
        -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
    'Made a certificate for testing.'
}

# A copy, so that the package for the Store stays as it was.
$signed = Join-Path $here "work\test$([IO.Path]::GetExtension($package))"
Copy-Item -Force $package $signed
$said = & (Join-Path $here 'tools\signtool.exe') sign /fd SHA256 /sha1 $certificate.Thumbprint $signed 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) { throw "Signing failed:`n$said" }
'Signed the package.'

if (-not (Test-Path "Cert:\LocalMachine\TrustedPeople\$($certificate.Thumbprint)")) {
    'Windows now asks to trust the test certificate on this PC.'
    $public = Join-Path $here 'work\test-certificate.cer'
    [void](Export-Certificate -Cert $certificate -FilePath $public)
    Start-AsAdministrator '-Trust' $public
}

Add-AppxPackage -Path $signed -ForceApplicationShutdown -ForceUpdateFromAnyVersion
$installed = Get-AppxPackage $identity.Name
"Installed $($installed.Name) $($installed.Version). It is in the Start menu as Mirador Mail."
