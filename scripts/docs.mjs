// Builds the files shipped next to the app: the manual and third-party notices.
import {execFileSync} from 'node:child_process'
import {mkdirSync,readdirSync,readFileSync,writeFileSync} from 'node:fs'
import {dirname,join} from 'node:path'
import {marked} from 'marked'

const root=join(import.meta.dirname,'..'), out=join(root,'dist-docs')
mkdirSync(out,{recursive:true})

const manuals=[
  ['manual.html','使用手冊.md','zh-Hant','Viryune 使用手冊','manual.en.html','English'],
  ['manual.en.html','manual.en.md','en','Viryune manual','manual.html','繁體中文']
]
for(const [file,source,tag,title,other,label] of manuals){
const body=marked.parse(readFileSync(join(root,'docs',source),'utf8'))
writeFileSync(join(out,file),`<!doctype html><html lang="${tag}"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${title}</title><style>
body{font:16px/1.7 "Microsoft JhengHei UI",sans-serif;max-width:820px;margin:40px auto;padding:0 20px;color:#1d2440;background:#fff}
h1,h2,h3{line-height:1.35}h2{margin-top:2em;border-bottom:1px solid #d9deee;padding-bottom:6px}a{color:#2f55c8}
table{border-collapse:collapse;width:100%}th,td{border:1px solid #d3d9ea;padding:7px 11px;text-align:left;vertical-align:top}th{background:#f1f3fb}
code{background:#eef0f8;padding:1px 5px;border-radius:4px}blockquote{margin:1em 0;padding:2px 16px;border-left:4px solid #9aa8e8;background:#f5f6fd}
@media(prefers-color-scheme:dark){body{color:#e6eaf8;background:#12172a}a{color:#93b4ff}h2{border-color:#303a5c}th,td{border-color:#38426a}th,code,blockquote{background:#1d2542}}
</style><p><a href="${other}">${label}</a></p>${body}</html>`)
}

// Everything linked into the Windows build, without build tools and tests.
const meta=JSON.parse(execFileSync('cargo',['metadata','--locked','--format-version','1','--manifest-path',join(root,'src-tauri/Cargo.toml'),'--filter-platform','x86_64-pc-windows-msvc'],{maxBuffer:1<<28}))
const nodes=new Map(meta.resolve.nodes.map(n=>[n.id,n])), used=new Set(), queue=[meta.resolve.root]
while(queue.length){
  const id=queue.pop()
  if(used.has(id))continue
  used.add(id)
  for(const d of nodes.get(id).deps)if(d.dep_kinds.some(k=>k.kind===null))queue.push(d.pkg)
}
const vue=['vue','@vue/runtime-dom','@vue/runtime-core','@vue/reactivity','@vue/shared'].map(name=>{
  const dir=join(root,'node_modules',name), p=JSON.parse(readFileSync(join(dir,'package.json')))
  return {name,version:p.version,license:p.license,url:'https://github.com/vuejs/core',dir}
})
const parts=[...meta.packages.filter(p=>used.has(p.id)&&p.source).map(p=>({
  name:p.name,version:p.version,license:p.license??'see text',url:p.repository??`https://crates.io/crates/${p.name}`,dir:dirname(p.manifest_path)})),...vue]
  .sort((a,b)=>a.name.localeCompare(b.name))
const texts=new Map(), missing=[]
for(const p of parts){
  const files=readdirSync(p.dir,{withFileTypes:true}).filter(f=>f.isFile()&&/^(licen[cs]e|copying|notice|unlicense|copyright)/i.test(f.name))
  if(!files.length)missing.push(p)
  for(const f of files){
    const text=readFileSync(join(p.dir,f.name),'utf8').replaceAll('\r\n','\n').trim()
    texts.set(text,[...(texts.get(text)??[]),`${p.name} ${p.version}`])
  }
}
const rule='\n'+'='.repeat(78)+'\n'
writeFileSync(join(out,'THIRD-PARTY-NOTICES.txt'),'\ufeff'+[
  'Viryune includes the open source components listed below.\nViryune itself is available under the MIT License, see LICENSE.txt.\nUnmodified source code of every component, including those under MPL-2.0, is available at the address shown.',
  parts.map(p=>`${p.name} ${p.version}\n    ${p.license}\n    ${p.url}`).join('\n'),
  'The following packages do not contain a separate license file. Their declared license is listed above:\n'+missing.map(p=>`${p.name} ${p.version} (${p.license})`).join('\n'),
  ...[...texts].map(([text,names])=>names.join(', ')+'\n\n'+text)
].join(rule).replaceAll('\n','\r\n'))
console.log(`manuals, notices for ${parts.length} components, ${texts.size} license texts, ${missing.length} without file: ${missing.map(p=>p.name+' '+p.license).join(', ')}`)
