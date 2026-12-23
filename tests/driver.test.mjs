import {test} from 'node:test'
import assert from 'node:assert/strict'
import {patch} from '../driver/prepare.mjs'

const adapter=`
DPF(D_VERBOSE, ("DoNotCreateDataFiles: %u", flag));
for (ULONG i=0;i<g_cRenderEndpoints;++i) { install(); }
InstallAllCaptureFilters(_In_ PADAPTERCOMMON _pAdapterCommon){
  auto p=g_CaptureEndpoints;
  for(int j=0;j<count;j++){create(p[j]);}
  return status;
}`
const pairs='g_RenderEndpoints[] = { &SpeakerMiniports, &OtherMiniports };'
const inf='Root\\sysvad_ComponentizedAudioSample\nSYSVAD_SA.DeviceDesc = "Device"\nSYSVAD.WaveSpeaker.szPname="Speaker"\nSYSVAD.TopologySpeaker.szPname="Speaker"\n[SYSVAD.I.TopologySpeaker.AddReg]\r\n'
test('lab staging limits render, suppresses captures and uses a separate lab hardware ID',()=>{
 const out=patch(adapter,pairs,inf)
 assert.ok(out.adapter.includes('&& i < 1'))
 assert.ok(!out.adapter.includes('g_CaptureEndpoints'))
 assert.ok(out.adapter.includes('g_DoNotCreateDataFiles = 1'))
 assert.ok(out.inf.includes('Root\\ViryuneAudioLab'))
 assert.ok(out.inf.includes('"Viryune Audio"'))
 assert.ok(out.inf.includes('HKR,EP\\0,"{9D0EAEB3-1034-4272-A4A1-90BD3FB22482},2",,"Viryune.Audio.Lab.1"'))
})
test('refuse changed layouts or ambiguous patch locations',()=>{
 assert.throws(()=>patch(adapter,pairs.replace('Speaker','HDMI'),inf))
 assert.throws(()=>patch(adapter+adapter,pairs,inf))
 assert.throws(()=>patch(adapter,pairs,''))
 assert.throws(()=>patch(adapter,pairs,inf.replace('TopologySpeaker.AddReg','Another.AddReg')))
})

import {verifyInf} from '../driver/build.mjs'
test('generated INF must retain the lab hardware ID and discovery property',()=>{
 const output=patch(adapter,pairs,inf).inf
 verifyInf(output)
 assert.throws(()=>verifyInf(inf))
 assert.throws(()=>verifyInf(output.replace('Lab.1','Lab.2')))
 assert.throws(()=>verifyInf(output+'\nRoot\\sysvad_ComponentizedAudioSample'))
})

import {mkdtempSync, mkdirSync, writeFileSync, readFileSync,copyFileSync,rmSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {spawnSync} from 'node:child_process'
test('stage in an independent tree, retain WIL and never overwrite input or previous build',()=>{
 const tmp=mkdtempSync(join(tmpdir(),'viryune-stage-'))
 try{
   const root=join(tmp,'samples'), source=join(root,'audio','sysvad')
   const tablet=join(source,'TabletAudioSample')
   mkdirSync(tablet,{recursive:true})
   mkdirSync(join(root,'wil','include','wil'),{recursive:true})
   writeFileSync(join(root,'wil','include','wil','result.h'),'sample')
   writeFileSync(join(tablet,'minipairs.h'),pairs)
   writeFileSync(join(source,'adapter.cpp'),adapter)
   writeFileSync(join(tablet,'ComponentizedAudioSample.inx'),'\ufeff'+inf,'utf16le')
   const script=join(tmp,'prepare.mjs')
   copyFileSync(new URL('../driver/prepare.mjs',import.meta.url),script)
   copyFileSync(new URL('../driver/render-only.mjs',import.meta.url),join(tmp,'render-only.mjs'))
   const run=()=>spawnSync(process.execPath,[script,source],{encoding:'utf8'})
   const first=run()
   assert.equal(first.status,0,first.stderr)
   assert.equal(readFileSync(join(source,'adapter.cpp'),'utf8'),adapter)
   assert.equal(readFileSync(join(tmp,'work','wil','include','wil','result.h'),'utf8'),'sample')
   verifyInf(readFileSync(join(tmp,'work','audio','sysvad','TabletAudioSample','ComponentizedAudioSample.inx'),'utf16le'))
   assert.notEqual(run().status,0)
 }finally{rmSync(tmp,{recursive:true})}
})
import {inspectKits} from '../driver/build.mjs'
test('SDK alone does not satisfy the x64 audio driver preflight',()=>{
 const root=mkdtempSync(join(tmpdir(),'viryune-kit-'))
 try{
  const v='10.0.26100.0'
  const add=(file)=>{mkdirSync(join(root,file,'..'),{recursive:true});writeFileSync(join(root,file),'')}
  add('Include/'+v+'/um/Windows.h')
  assert.deepEqual(inspectKits(root),[{version:v,sdk:true,header:false,library:false}])
  add('Include/'+v+'/km/portcls.h')
  add('Lib/'+v+'/km/x64/portcls.lib')
  assert.deepEqual(inspectKits(root),[{version:v,sdk:true,header:true,library:true}])
 }finally{rmSync(root,{recursive:true})}
})

import {verifyLabPackage} from '../driver/build.mjs'
import {renderOnly} from '../driver/render-only.mjs'
import {existsSync} from 'node:fs'
const upstream=new URL('../driver/upstream/Windows-driver-samples/audio/sysvad/',import.meta.url)
test('real SysVAD patch only declares one render endpoint and no capture or sample DLLs',{skip:!existsSync(upstream)},()=>{
 const read=file=>{
  const b=readFileSync(new URL(file,upstream))
  return b.toString(b[0]===255?'utf16le':'latin1')
 }
 const result=patch(read('adapter.cpp'),read('TabletAudioSample/minipairs.h'),read('TabletAudioSample/ComponentizedAudioSample.inx'))
 const rendered=renderOnly(result.inf).replace(/^DriverVer.*$/m,'DriverVer=12/24/2026,0.8.4.0')
 const pe=Buffer.alloc(512)
 pe.write('MZ');pe.writeUInt32LE(128,60);pe.writeUInt32LE(0x4550,128)
 pe.writeUInt16LE(0x8664,132);pe.writeUInt16LE(1,220)
 verifyLabPackage(rendered,pe)
 assert.throws(()=>verifyLabPackage(rendered.replace('KSCATEGORY_RENDER','KSCATEGORY_CAPTURE'),pe))
 assert.throws(()=>verifyLabPackage(rendered+'\nextra.dll',pe))
 pe.writeUInt16LE(0x14c,132)
 assert.throws(()=>verifyLabPackage(rendered,pe))
})
