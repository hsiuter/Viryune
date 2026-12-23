import {execFileSync} from 'node:child_process'
import {copyFileSync,mkdirSync,existsSync,globSync,readFileSync,writeFileSync} from 'node:fs'
import {join,resolve,dirname} from 'node:path'
import {pathToFileURL} from 'node:url'

export function verifyInf(text){
  for(const field of ['root\\viryuneaudiolab','{9d0eaeb3-1034-4272-a4a1-90bd3fb22482},2','viryune.audio.lab.1']){
    if(!text.toLowerCase().includes(field))throw Error('Unexpected INF: missing '+field)
  }
  if(/root\\sysvad_componentizedaudiosample/i.test(text))throw Error('Original sample ID remains')
}

const here=import.meta.dirname
const list=(cwd,pattern)=>existsSync(cwd)?globSync(pattern,{cwd}).map(p=>join(cwd,p)):[]
export function inspectKits(kits){
  const entries=list(kits,'Include/*').map(dir=>dir.slice(dirname(dir).length+1))
    .filter(v=>/^10\.0\.\d+\.\d+$/.test(v)).sort((a,b)=>b.localeCompare(a,'en',{numeric:true}))
  return entries.map(v=>({
    version:v,
    sdk:existsSync(join(kits,'Include',v,'um','Windows.h')),
    header:existsSync(join(kits,'Include',v,'km','portcls.h')),
    library:existsSync(join(kits,'Lib',v,'km','x64','portcls.lib'))
  }))
}
function check(){
  const pf=process.env['ProgramFiles(x86)']
  const kits=process.env.WindowsSdkDir||join(pf,'Windows Kits/10')
  const versions=inspectKits(kits)
  console.log('Windows Kits:',kits)
  for(const v of versions){
    console.log(v.version,'SDK:',v.sdk?'OK':'missing','WDK portcls.h:',v.header?'OK':'missing','x64 portcls.lib:',v.library?'OK':'missing')
  }
  const kit=versions.find(v=>v.sdk&&v.header&&v.library)?.version
  const vswhere=join(pf,'Microsoft Visual Studio/Installer/vswhere.exe')
  const installs=existsSync(vswhere)?JSON.parse(execFileSync(vswhere,['-products','*','-format','json','-utf8'],{encoding:'utf8'}).replace(/^\uFEFF/,'')):[]
  const vs=installs.map(v=>v.installationPath).find(dir=>
    list(dir,'MSBuild/Microsoft/VC/*/Platforms/x64/PlatformToolsets/WindowsKernelModeDriver10.0').length&&
    existsSync(join(dir,'MSBuild/Current/Bin/amd64/MSBuild.exe')))
  console.log('WDK + SDK (x64):',kit??'missing')
  console.log('Visual Studio with kernel driver toolset:',vs??'missing')
  if(vs)console.log('MSVC x64 Spectre libraries:',list(vs,'VC/Tools/MSVC/*/lib/spectre/x64/libcmt.lib').length?'found':'missing')
  return kit&&vs?{kit,kits,msbuild:join(vs,'MSBuild/Current/Bin/amd64/MSBuild.exe')}:null
}

export function verifyLabPackage(text,bytes){
  verifyInf(text)
  const interfaces=text.split(/\r?\n/).filter(l=>/^AddInterface=/i.test(l))
  if(interfaces.length!==5||interfaces.some(l=>!/SYSVAD\.I\.(Wave|Topology)Speaker\s*$/i.test(l))
      ||interfaces.filter(l=>l.includes('KSCATEGORY_RENDER')).length!==1)
    throw Error('Unexpected endpoint interfaces')
  if(!/^DriverVer\s*=.*?,0\.8\.4\.0\s*$/im.test(text)||
     !/^ServiceBinary=%13%\\ViryuneAudioLab\.sys\s*$/im.test(text)||
     !/^CatalogFile\s*=\s*ViryuneAudioLab\.cat\s*$/im.test(text)||
     /TODO-|\.dll\b|KSCATEGORY_CAPTURE|KEYWORDDETECTOR/i.test(text))
    throw Error('Driver package metadata mismatch')
  const pe=bytes.readUInt32LE(60)
  if(bytes.toString('ascii',0,2)!=='MZ'||bytes.readUInt32LE(pe)!==0x4550||
     bytes.readUInt16LE(pe+4)!==0x8664||bytes.readUInt16LE(pe+92)!==1)
    throw Error('Expected native x64 PE')
}

function run(){
  if(process.platform!=='win32')throw Error('Windows WDK build host required')
  const tools=check()
  const arg=process.argv[2]
  if(!arg||arg==='--check'){if(!tools)process.exitCode=2;return}
  if(!tools)throw Error('Install matching WDK and Visual Studio integration on a build host')
  const src=resolve(arg)
  const invoke=(exe,args,cwd=here)=>execFileSync(exe,args,{cwd,stdio:'inherit'})
  const stage='lab-'+Date.now()
  const work=join(here,'work',stage)
  invoke(process.execPath,[join(here,'prepare.mjs'),join(src,'audio','sysvad'),stage])
  const dir=join(work,'audio','sysvad')
  for(const item of ['EndpointsCommon','TabletAudioSample']){
    const project=join(dir,item,item+'.vcxproj')
    invoke(tools.msbuild,[project,'/m:1','/nr:false','/p:PreferredToolArchitecture=x64','/v:minimal','/t:Build','/p:Configuration=Release','/p:Platform=x64',
      '/p:WDKContentRoot='+tools.kits+'\\','/p:SignMode=Off','/p:DeployOnBuild=false','/p:WindowsTargetPlatformVersion='+tools.kit],dir)
  }
  const inf=list(dir,'**/ComponentizedAudioSample.inf')
  const sys=list(dir,'**/*.sys')
  if(inf.length!==1||sys.length!==1||!sys[0].endsWith('ViryuneAudioLab.sys'))throw Error('Missing generated INF or driver')
  for(const path of inf){
    const bytes=readFileSync(path)
    verifyLabPackage(bytes.toString(bytes[0]===255?'utf16le':'latin1'),readFileSync(sys[0]))
  }

  const pkg=join(work,'unsigned-x64')
  mkdirSync(pkg)
  const manifest=join(pkg,'ViryuneAudioLab.inf')
  copyFileSync(inf[0],manifest)
  copyFileSync(sys[0],join(pkg,'ViryuneAudioLab.sys'))
  const verifier=join(tools.kits,'Tools',tools.kit,'x64','infverif.exe')
  for(const flag of ['/w','/h'])invoke(verifier,[flag,'/v',manifest])
  invoke(join(tools.kits,'bin',tools.kit,'x86','Inf2Cat.exe'),['/driver:'+pkg,'/os:10_NI_X64,10_GE_X64','/uselocaltime'])
  if(!existsSync(join(pkg,'ViryuneAudioLab.cat')))throw Error('Catalog not produced')
  const gitHead=cwd=>execFileSync('git',['rev-parse','HEAD'],{cwd,encoding:'utf8'}).trim()
  const report={version:'0.8.4.0',kit:tools.kit,sysvad:gitHead(src),wil:gitHead(join(src,'wil')),package:pkg,signed:false,installed:false}
  writeFileSync(join(work,'build-report.json'),JSON.stringify(report,null,2))
  copyFileSync(join(src,'LICENSE'),join(work,'LICENSE-SysVAD.txt'))
  console.log('Unsigned lab package, not installed:',pkg)
}
if(process.argv[1]&&import.meta.url===pathToFileURL(process.argv[1]).href)run()
