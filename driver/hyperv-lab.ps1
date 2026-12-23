#requires -Version 5.1
[CmdletBinding(SupportsShouldProcess)]
param(
  [ValidateSet('Check','Create','Baseline')][string]$Action='Check',
  [string]$Iso,
  [string]$Root
)
$ErrorActionPreference='Stop'
if(!$Root){$Root=Join-Path $PSScriptRoot 'work/HyperV'}
$name='Viryune-Audio-Lab'
$point='Clean-Windows-before-Viryune'
$folder=Join-Path $Root $name
$disk=Join-Path $folder 'Windows11.vhdx'
$admin=([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$service=Get-Service vmms -ErrorAction SilentlyContinue
$tools=[bool](Get-Command New-VM -ErrorAction SilentlyContinue)
$ready=$tools -and $service.Status -eq 'Running'
if($Iso){
  $image=Get-Item -LiteralPath $Iso
  if($image.PSIsContainer -or $image.Extension -ne '.iso' -or !$image.Length){throw 'Select a Windows 11 x64 ISO file.'}
}
if($Action -eq 'Check'){
  [pscustomobject]@{
    Administrator=$admin
    HyperVTools=$tools
    VMMS=if($service){[string]$service.Status}else{'Unavailable'}
    VM=if($ready){(Get-VM -Name $name -ErrorAction SilentlyContinue).State}else{'Unknown'}
    ISO=if($image){$image.FullName}else{'Not supplied'}
    Folder=$folder
  }
  return
}
if($Action -eq 'Create' -and !$image){throw 'Provide -Iso with a Windows 11 x64 installation image.'}
if(!$ready){throw 'Hyper-V tools and running VMMS required. Check Hyper-V installation and restart status.'}
if($Action -eq 'Create'){
  if((Test-Path -LiteralPath $folder) -or (Get-VM | Where-Object Name -eq $name)){throw 'Existing VM or directory. Nothing overwritten.'}
  if(!$PSCmdlet.ShouldProcess($folder,'Create isolated Gen 2 VM, 4 vCPU, 8 GiB RAM, 80 GiB dynamic disk')){return}
  New-Item -ItemType Directory -Path $folder | Out-Null
  $vm=New-VM -Name $name -Generation 2 -MemoryStartupBytes 8GB -NewVHDPath $disk -NewVHDSizeBytes 80GB -Path $folder
  $vm.Id.ToString() | Set-Content -LiteralPath (Join-Path $folder 'vm.id')
  Set-VM -VM $vm -ProcessorCount 4 -AutomaticStartAction Nothing -AutomaticCheckpointsEnabled $false
  Get-VMNetworkAdapter -VM $vm | Disconnect-VMNetworkAdapter
  Set-VMKeyProtector -VM $vm -NewLocalKeyProtector
  Enable-VMTPM -VM $vm
  $dvd=Add-VMDvdDrive -VM $vm -Path $image.FullName -PassThru
  Set-VMFirmware -VM $vm -EnableSecureBoot On -FirstBootDevice $dvd
  Get-VM -Id $vm.Id | Select-Object Name,State,Generation,ProcessorCount,MemoryStartup
  return
}
$id=[guid](Get-Content -LiteralPath (Join-Path $folder 'vm.id') -Raw).Trim()
$vm=Get-VM -Id $id
if($vm.Name -ne $name -or $vm.State -ne 'Off'){throw 'Shut down the matching lab VM before taking a baseline.'}
if(Get-VMSnapshot -VM $vm | Where-Object Name -eq $point){throw 'Baseline already exists.'}
if($PSCmdlet.ShouldProcess($name,'Create clean Windows checkpoint')){
  Checkpoint-VM -VM $vm -SnapshotName $point -Passthru
}

