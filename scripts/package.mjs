// Builds the installer without local folder paths, and refuses a build that still has any.
import {execFileSync} from 'node:child_process'
import {copyFileSync,mkdirSync,readFileSync,writeFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {homedir} from 'node:os'
import {join,resolve} from 'node:path'

const root=resolve(import.meta.dirname,'..'), home=homedir()
const target=resolve(process.env.CARGO_TARGET_DIR??join(root,'src-tauri/target/pkg'))
const {version}=JSON.parse(readFileSync(join(root,'package.json')))
// rustc uses the last matching prefix, so the specific ones come after the home folder.
const flags=[[home,'home'],[process.env.CARGO_HOME??join(home,'.cargo'),'cargo'],[process.env.RUSTUP_HOME??join(home,'.rustup'),'rustup'],[root,'viryune']]
  .map(([from,to])=>`--remap-path-prefix=${from}=${to}`)
const env={...process.env,CARGO_TARGET_DIR:target,CARGO_ENCODED_RUSTFLAGS:flags.join('\x1f')}
const node=(...args)=>execFileSync(process.execPath,args,{cwd:root,env,stdio:'inherit'})
node('node_modules/vite/bin/vite.js','build')
node('scripts/docs.mjs')
node('node_modules/@tauri-apps/cli/tauri.js','build','--ci')

const exe=join(target,'release/viryune-studio.exe'), setup=join(target,`release/bundle/nsis/Viryune Studio_${version}_x64-setup.exe`)
const shipped=[exe,setup,join(root,'dist-docs/manual.html'),join(root,'dist-docs/manual.en.html'),join(root,'dist-docs/THIRD-PARTY-NOTICES.txt')]
const found=[]
for(const file of shipped){
  const data=readFileSync(file)
  for(const text of [data.toString('latin1'),data.toString('utf16le'),data.subarray(1).toString('utf16le')])
    for(const secret of [home,home.replaceAll('\\','/'),root,root.replaceAll('\\','/')])
      if(text.toLowerCase().includes(secret.toLowerCase()))found.push(file)
  if(/[a-z]:[\\/]+users[\\/]/i.test(data.toString('latin1')))found.push(file)
}
if(found.length){console.error('Local paths found, do not publish:',[...new Set(found)]);process.exit(1)}

const out=join(root,'release',version), name=`Viryune-Studio-${version}-x64-setup.exe`
mkdirSync(out,{recursive:true})
copyFileSync(setup,join(out,name))
const hash=createHash('sha256').update(readFileSync(setup)).digest('hex')
writeFileSync(join(out,'SHA256SUMS.txt'),`${hash}  ${name}\n`)
console.log(`No local paths. ${join(out,name)}\n${hash}`)
