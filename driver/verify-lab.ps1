#requires -Version 7.2
param([string]$Bundle=$PSScriptRoot)
$ErrorActionPreference='Stop'
$manifest=Get-Content -LiteralPath "$Bundle/hashes.json" -Raw | ConvertFrom-Json -AsHashtable
$files=@('driver/ViryuneAudioLab.sys','driver/ViryuneAudioLab.inf','driver/viryuneaudiolab.cat','ViryuneAudioLab.cer','report.json','LICENSE-SysVAD.txt','LICENSE-WIL.txt','verify-lab.ps1','VM.md')
foreach($file in $files){
  if((Get-FileHash -LiteralPath "$Bundle/$file" -Algorithm SHA256).Hash -ne $manifest[$file]){throw "Hash mismatch: $file"}
}
$meta=Get-Content -LiteralPath "$Bundle/report.json" -Raw | ConvertFrom-Json
$leaf=[System.Security.Cryptography.X509Certificates.X509Certificate2]::new([IO.File]::ReadAllBytes((Resolve-Path "$Bundle/ViryuneAudioLab.cer").Path))
if(!$meta.signed -or $meta.version -ne '0.8.4.0' -or $leaf.Thumbprint -ne $meta.certificate -or $leaf.NotAfter -le (Get-Date) -or $leaf.NotBefore -gt (Get-Date)){throw 'Invalid or expired test certificate/report'}
foreach($ext in 'cat','sys'){
  $bytes=[IO.File]::ReadAllBytes((Resolve-Path "$Bundle/driver/ViryuneAudioLab.$ext").Path)
  if($ext -eq 'sys'){
    # PE32+ security directory points to WIN_CERTIFICATE (8-byte header).
    $pe=[BitConverter]::ToUInt32($bytes,60)
    if([BitConverter]::ToUInt16($bytes,$pe+24) -ne 0x20b){throw 'Expected PE32+'}
    $off=[BitConverter]::ToUInt32($bytes,$pe+168)
    $len=[BitConverter]::ToUInt32($bytes,$off)
    if(!$off -or $len -le 8 -or $off+$len -gt $bytes.Length){throw 'Bad signature bounds'}
    $bytes=$bytes[($off+8)..($off+$len-1)]
  }
  $cms=[System.Security.Cryptography.Pkcs.SignedCms]::new()
  $cms.Decode($bytes)
  $cms.CheckSignature($true)
  if($cms.SignerInfos.Count -ne 1 -or $cms.SignerInfos[0].Certificate.Thumbprint -ne $leaf.Thumbprint){throw "Wrong signer: $ext"}
}
"SHA256 and CMS signature checks passed. No Windows trust or driver load check. Expires $($meta.expires)"

