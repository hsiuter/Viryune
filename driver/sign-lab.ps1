#requires -Version 7.2
using namespace System.Security.Cryptography
using namespace System.Security.Cryptography.X509Certificates
param([Parameter(Mandatory)][ValidatePattern('^lab-[0-9]+$')][string]$Stage)
$ErrorActionPreference='Stop'
$work=Join-Path $PSScriptRoot "work/$Stage"
$meta=Get-Content -LiteralPath "$work/build-report.json" -Raw | ConvertFrom-Json
if($meta.version -ne '0.8.4.0' -or $meta.signed -or $meta.kit -notmatch '^10\.0\.\d+\.0$'){throw 'Rebuild v0.8.4 first.'}
$kits=Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10'
$sign=Join-Path $kits "bin/$($meta.kit)/x64/signtool.exe"
$catTool=Join-Path $kits "bin/$($meta.kit)/x86/Inf2Cat.exe"
$infTool=Join-Path $kits "Tools/$($meta.kit)/x64/InfVerif.exe"
$bundle=Join-Path $work ('test-'+[guid]::NewGuid().ToString('N').Substring(0,8))
$pkg=Join-Path $bundle 'driver'
New-Item -ItemType Directory -Path $pkg | Out-Null
$sys=Join-Path $pkg 'ViryuneAudioLab.sys'
$inf=Join-Path $pkg 'ViryuneAudioLab.inf'
$cat=Join-Path $pkg 'ViryuneAudioLab.cat'
Copy-Item -LiteralPath "$work/unsigned-x64/ViryuneAudioLab.sys","$work/unsigned-x64/ViryuneAudioLab.inf" -Destination $pkg
if((Get-Item $sys).VersionInfo.FileVersion -ne $meta.version -or !(Select-String -LiteralPath $inf -SimpleMatch 'Root\ViryuneAudioLab' -Quiet)){throw 'Unexpected package'}
& $infTool /w $inf
if($LASTEXITCODE){throw 'InfVerif /w failed'}
& $infTool /h $inf
if($LASTEXITCODE){throw 'InfVerif /h failed'}

# Independent, short-lived test leaf. No host trust store modifications.
$rsa=[RSA]::Create(3072)
$pfx=Join-Path ([IO.Path]::GetTempPath()) (([guid]::NewGuid().ToString('N'))+'.pfx')
try {
  $request=[CertificateRequest]::new('CN=Viryune Audio Lab 0.8.4 TEST ONLY',$rsa,[HashAlgorithmName]::SHA256,[RSASignaturePadding]::Pkcs1)
  $request.CertificateExtensions.Add([X509BasicConstraintsExtension]::new($false,$false,0,$true))
  $request.CertificateExtensions.Add([X509KeyUsageExtension]::new([X509KeyUsageFlags]::DigitalSignature,$true))
  $eku=[OidCollection]::new()
  [void]$eku.Add([Oid]::new('1.3.6.1.5.5.7.3.3'))
  $request.CertificateExtensions.Add([X509EnhancedKeyUsageExtension]::new($eku,$true))
  $now=[DateTimeOffset]::UtcNow
  $cert=$request.CreateSelfSigned($now.AddMinutes(-5),$now.AddDays(30))
  $pw=[Convert]::ToBase64String([RandomNumberGenerator]::GetBytes(36))
  [IO.File]::WriteAllBytes($pfx,$cert.Export([X509ContentType]::Pfx,$pw))
  [IO.File]::WriteAllBytes("$bundle/ViryuneAudioLab.cer",$cert.Export([X509ContentType]::Cert))
  & $sign sign /fd SHA256 /f $pfx /p $pw $sys
  if($LASTEXITCODE){throw 'Embedded signature failed'}
  & $catTool "/driver:$pkg" /os:10_NI_X64,10_GE_X64 /uselocaltime
  if($LASTEXITCODE -or !(Test-Path -LiteralPath $cat)){throw 'Catalog failed'}
  & $sign sign /fd SHA256 /f $pfx /p $pw $cat
  if($LASTEXITCODE){throw 'Catalog signature failed'}
  $meta | Add-Member -NotePropertyMembers @{certificate=$cert.Thumbprint;expires=$cert.NotAfter.ToUniversalTime().ToString('o');purpose='isolated VM only'}
  $meta.signed=$true
  $meta.package='driver'
  $meta | ConvertTo-Json | Set-Content -LiteralPath "$bundle/report.json" -Encoding utf8
} finally {
  if(Test-Path -LiteralPath $pfx){Remove-Item -LiteralPath $pfx -Force}
  if($cert){$cert.Dispose()}
  $rsa.Dispose()
  $pw=$null
}
Copy-Item -LiteralPath "$work/LICENSE-SysVAD.txt" -Destination $bundle
Copy-Item -LiteralPath "$work/wil/LICENSE" -Destination "$bundle/LICENSE-WIL.txt"
Write-Output "Test bundle: $bundle"
Copy-Item -LiteralPath "$PSScriptRoot/verify-lab.ps1","$PSScriptRoot/VM.md" -Destination $bundle
$hashes=[ordered]@{}
foreach($item in (Get-ChildItem -LiteralPath $bundle -Recurse -File)){
  $key=[IO.Path]::GetRelativePath($bundle,$item.FullName).Replace('\','/')
  $hashes[$key]=(Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
}
$hashes | ConvertTo-Json | Set-Content -LiteralPath "$bundle/hashes.json"
& "$PSScriptRoot/verify-lab.ps1" -Bundle $bundle
$archive="$bundle.zip"
Compress-Archive -Path "$bundle/*" -DestinationPath $archive
"Archive: $archive"
(Get-FileHash -LiteralPath $archive).Hash
