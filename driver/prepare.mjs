import {renderOnly} from './render-only.mjs'
import {cpSync,readFileSync,writeFileSync,mkdirSync,realpathSync,lstatSync,existsSync} from 'node:fs'
import {resolve,join,basename} from 'node:path'
import {pathToFileURL} from 'node:url'

// Apply only to a disposable copy of the Microsoft sample, never to installed files.
function once(text,pattern,replacement){
  if([...text.matchAll(new RegExp(pattern.source,'g'+pattern.flags))].length!==1)
    throw Error('Unexpected SysVAD revision: '+pattern.source)
  return text.replace(pattern,replacement)
}
export function patch(adapter,pairs,inf){
  const entries=pairs.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g,'')
    .match(/\bg_RenderEndpoints\s*\[[^\]]*\]\s*=\s*\{([^}]+)\}/)?.[1]
  if(!entries || !/^\s*&\s*\w*SpeakerMiniports\s*,/i.test(entries))
    throw Error('Verify the first SysVAD render endpoint is the speaker')
  adapter=once(adapter,/\bi\s*<\s*g_cRenderEndpoints\b/,'i < g_cRenderEndpoints && i < 1')
  adapter=once(adapter,/(\bInstallAllCaptureFilters\s*\([^;{}]*_pAdapterCommon\s*\)\s*\{)[^{}]*\bg_CaptureEndpoints\b[^{}]*\{[^{}]*\}[^{}]*\}/,`$1
    UNREFERENCED_PARAMETER(_pDeviceObject);
    UNREFERENCED_PARAMETER(_pIrp);
    UNREFERENCED_PARAMETER(_pAdapterCommon);
    return STATUS_SUCCESS;
}`)
  adapter=once(adapter,/DPF\s*\(\s*D_VERBOSE\s*,\s*\(\s*"DoNotCreateDataFiles:/,`
    // Viryune lab: no WAV dumps, tone generation, or accessory endpoints.
    g_DoNotCreateDataFiles = 1;
    g_DisableToneGenerator = 1;
#ifdef SYSVAD_BTH_BYPASS
    g_DisableBthScoBypass = 1;
#endif
#ifdef SYSVAD_USB_SIDEBAND
    g_DisableUsbSideband = 1;
#endif
#ifdef SYSVAD_A2DP_SIDEBAND
    g_DisableA2dpSideband = 1;
#endif
    $&`)
  inf=once(inf,/Root\\sysvad_ComponentizedAudioSample\b/i,'Root\\ViryuneAudioLab')
  inf=once(inf,/^(\s*SYSVAD_SA\.DeviceDesc\s*=\s*)"[^"]*"/im,'$1"Viryune Audio Lab"')
  inf=once(inf,/^(\s*SYSVAD\.WaveSpeaker\.szPname\s*=\s*)"[^"]*"/im,'$1"Viryune Audio"')
  inf=once(inf,/^(\s*SYSVAD\.TopologySpeaker\.szPname\s*=\s*)"[^"]*"/im,'$1"Viryune Audio"')
  // Endpoint discovery hint only. Do not grant permissions based on this value.
  inf=once(inf,/^\[SYSVAD\.I\.TopologySpeaker\.AddReg\][ \t]*\r?$/im,
    '[SYSVAD.I.TopologySpeaker.AddReg]\r\nHKR,EP\\0,"{9D0EAEB3-1034-4272-A4A1-90BD3FB22482},2",,"Viryune.Audio.Lab.1"')
  return {adapter,inf}
}

if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href){
  if(!process.argv[2])throw Error('Usage: node driver/prepare.mjs <local Windows-driver-samples/audio/sysvad>')
  const source=realpathSync(process.argv[2])
  const target=resolve(import.meta.dirname,'work',process.argv[3]??'.')
  if(process.argv[3]&&!/^lab-[0-9]+$/.test(process.argv[3]))throw Error('Invalid staging name')
  const adapter='adapter.cpp', inf='TabletAudioSample/ComponentizedAudioSample.inx'
  const encodings=new Map()
  const read=file=>{
    const raw=readFileSync(join(source,file))
    const encoding=raw[0]===255&&raw[1]===254?'utf16le':'latin1'
    encodings.set(file,encoding)
    return raw.toString(encoding)
  }
  const result=patch(read(adapter),read('TabletAudioSample/minipairs.h'),read(inf))
  if(target.toLowerCase().startsWith(source.toLowerCase()))throw Error('Source must be outside the lab')
  const root=resolve(source,'../..')
  const wil=join(root,'wil')
  if(!existsSync(join(wil,'include','wil','result.h')))throw Error('Missing wil submodule in sample repository')
  if(process.argv[3])mkdirSync(join(import.meta.dirname,'work'),{recursive:true})
  mkdirSync(target)
  const dest=join(target,'audio','sysvad')
  const options={recursive:true,errorOnExist:true,force:false,filter:path=>{
    if(lstatSync(path).isSymbolicLink())throw Error('Use a clean source tree without links')
    return !/^(\.git|\.vs|x64|arm64|Debug|Release|obj|bin)$/i.test(basename(path))
  }}
  cpSync(source,dest,options)
  cpSync(wil,join(target,'wil'),options)
  for(const file of ['LICENSE','Directory.Build.props','Directory.Build.targets','Directory.Packages.props','audio/Directory.Build.props','audio/Directory.Build.targets']){
    if(existsSync(join(root,file)))cpSync(join(root,file),join(target,file),options)
  }
  writeFileSync(join(dest,adapter),result.adapter,encodings.get(adapter))
  const project=join(dest,'TabletAudioSample/TabletAudioSample.vcxproj')
  if(process.argv[3]){
    result.inf='\ufeff'+renderOnly(result.inf)
    encodings.set(inf,'utf16le')
    writeFileSync(join(dest,'TabletAudioSample/TabletAudioSample.rc'),readFileSync(join(import.meta.dirname,'ViryuneAudioLab.rc')))
    const lib=join(dest,'EndpointsCommon/EndpointsCommon.vcxproj')
    writeFileSync(lib,readFileSync(lib,'utf8').replace('</Project>','<ItemDefinitionGroup><ClCompile><DebugInformationFormat>OldStyle</DebugInformationFormat></ClCompile></ItemDefinitionGroup></Project>'))
    const xml=once(readFileSync(project,'utf8'),/<Inf Exclude="[^"]*" Include="\*\.inx" \/>/,'<Inf Include="ComponentizedAudioSample.inx"><SpecifyDriverVerDirectiveVersion>true</SpecifyDriverVerDirectiveVersion><TimeStamp>0.8.4.0</TimeStamp></Inf>')
    writeFileSync(project,xml.replace('</Project>','<ItemDefinitionGroup><ClCompile><DebugInformationFormat>OldStyle</DebugInformationFormat></ClCompile><Link><Profile>false</Profile><GenerateDebugInformation>false</GenerateDebugInformation><AdditionalOptions>%(AdditionalOptions) /DEBUG:NONE</AdditionalOptions></Link></ItemDefinitionGroup></Project>').replaceAll('<TargetName>TabletAudioSample</TargetName>','<TargetName>ViryuneAudioLab</TargetName>'))
  }
  writeFileSync(join(dest,inf),result.inf,encodings.get(inf))
  console.log('Prepared source only. Review in an isolated WDK environment:',dest)
}
