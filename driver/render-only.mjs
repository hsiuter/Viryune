// Keep only the static speaker's topology and wave interfaces. All edits are
// applied to the disposable WDK tree, never the Microsoft checkout.
export function renderOnly(inf){
  const sections=new Map()
  let key
  for(const raw of inf.split(/\r?\n/)){
    const line=raw.trim()
    if(!line||line.startsWith(';'))continue
    if(line.startsWith('[')){
      key=line.slice(1,-1)
      if(sections.has(key))throw Error('Duplicate section '+key)
      sections.set(key,[])
    }else sections.get(key).push(raw)
  }
  const get=name=>{
    if(!sections.has(name))throw Error('Missing section '+name)
    return sections.get(name)
  }
  const keep=['Version','SourceDisksNames','SourceDisksFiles','Manufacturer','SYSVAD.NT$ARCH$.10.0...22621',
    'DestinationDirs','SYSVAD_SA.CopyList','SYSVAD_SA.AddReg','SYSVAD.I.WaveSpeaker','SYSVAD.I.WaveSpeaker.AddReg',
    'SYSVAD.I.TopologySpeaker','SYSVAD.I.TopologySpeaker.AddReg','SYSVAD_SA.NT','SYSVAD_SA.NT.Interfaces',
    'SYSVAD_SA.NT.Services','sysvad_ComponentizedAudioSample_Service_Inst','SYSVAD_SA.NT.HW','AUDIOHW.AddReg',
    'SYSVAD_SA.NT.Wdf','SYSVAD_SA_WdfSect']
  const interfaces=get('SYSVAD_SA.NT.Interfaces').filter(s=>/SYSVAD\.I\.(Wave|Topology)Speaker\s*$/i.test(s))
  if(interfaces.length!==5)throw Error('Check speaker interfaces')
  sections.set('SYSVAD_SA.NT.Interfaces',interfaces)
  sections.set('SYSVAD.I.TopologySpeaker.AddReg',get('SYSVAD.I.TopologySpeaker.AddReg').filter(s=>!/^HKR,FX/i.test(s)))
  sections.set('SYSVAD_SA.AddReg',get('SYSVAD_SA.AddReg').filter(s=>!/MEDIA_CATEGORIES|Drivers\\midi/i.test(s)))
  const body=keep.map(name=>['['+name+']',...get(name)].join('\n')).join('\n\n')
    .replace(/^(?:keyworddetector.*|.*=keyworddetector.*)$/gim,'')
    .replace(/,KEYWORDDETECTORCONTOSOADAPTER\.(CopyList|AddReg)/gi,'')
    .replace(/tabletaudiosample\.sys/gi,'ViryuneAudioLab.sys')
    .replace(/sysvad\.cat/gi,'ViryuneAudioLab.cat')
    .replace(/SYSVAD Driver Disk/g,'Viryune Audio Lab')
    .replace(/sysvad_componentizedaudiosample(?=,)/gi,'ViryuneAudioLab')
    .replace('wave,midi,mixer','wave,mixer').replace('wdmaud,swmidi,redbook','wdmaud')
  const strings=get('Strings').filter(line=>body.includes('%'+line.split('=')[0].trim()+'%'))
    .map(s=>s.replace(/"TODO-Set-(Manufacturer|Provider)"/,'"Viryune"')
      .replace(/^SYSVAD_ComponentizedAudioSample\.SvcDesc\s*=.*$/i,'SYSVAD_ComponentizedAudioSample.SvcDesc="Viryune Audio Lab"'))
  return (body+'\n\n[Strings]\n'+strings.join('\n')+'\n').replaceAll('\n','\r\n')
}
