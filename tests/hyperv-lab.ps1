$ErrorActionPreference='Stop'
$scriptFile=Join-Path $PSScriptRoot '../driver/hyperv-lab.ps1'
function Assert-LabFailure($call,$pattern){
  try{ & $call } catch{if($_.Exception.Message -like $pattern){return};throw}
  throw "Expected $pattern"
}
function Get-Service {param($Name) [pscustomobject]@{Status='Running'}}
function New-VM {throw 'Should never run'}
function Get-VM {param($Name) if($existing){[pscustomobject]@{Name='Viryune-Audio-Lab'}}}
$existing=$false
$root=Join-Path $PSScriptRoot ('../driver/work/'+[guid]::NewGuid())
$iso="$root.iso"
try{
  Set-Content -LiteralPath $iso -Value 'fixture'
  Assert-LabFailure {& $scriptFile Create -Root $root} '*Provide -Iso*'
  Assert-LabFailure {& $scriptFile Create -Iso $scriptFile -Root $root} '*ISO file*'
  & $scriptFile Create -Iso $iso -Root $root -WhatIf
  if(Test-Path -LiteralPath $root){throw 'Unexpected directory'}
  $existing=$true
  Assert-LabFailure {& $scriptFile Create -Iso $iso -Root $root -WhatIf} '*Nothing overwritten*'
  '4 VM preparation guard tests passed'
}finally{if(Test-Path -LiteralPath $iso){Remove-Item -LiteralPath $iso}}
