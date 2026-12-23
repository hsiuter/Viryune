import { readFileSync,writeFileSync } from 'node:fs'
// Rasterize the three brand paths into multiresolution 32-bit Windows icons.
const svg=readFileSync('src/viryune.svg','utf8')
const shapes=[...svg.matchAll(/<path d="([^"]+)" fill="#(\w+)"/g)].map(([,d,color])=>{
 const points=[]
 for(const [,op,coords] of d.matchAll(/([MLHQ])([0-9 ]+)/g)){
  const [x,y,a,b]=coords.split(' ').map(Number),last=points.at(-1)
  if(op==='Q'){
   for(let i=1;i<=16;i++){
    const t=i/16,u=1-t
    points.push([u*u*last[0]+2*u*t*x+t*t*a,u*u*last[1]+2*u*t*y+t*t*b])
   }
  }else points.push([x,op==='H'?last[1]:y])
 }
 return {points,color:Buffer.from(color,'hex').reverse()}
})
function inside(points,x,y){
 let hit=false, [a,b]=points.at(-1)
 for(const [c,d] of points){
  if((b>y)!==(d>y)&&x<(c-a)*(y-b)/(d-b)+a)hit=!hit
  a=c;b=d
 }
 return hit
}
const sizes=[16,24,32,48,64,128,256],head=Buffer.alloc(6+16*sizes.length)
head.writeUInt16LE(1,2);head.writeUInt16LE(sizes.length,4)
let offset=head.length
const layers=sizes.map((n,i)=>{
 const stride=Math.ceil(n/32)*4,buf=Buffer.alloc(40+n*n*4+n*stride),p=6+i*16
 head[p]=head[p+1]=n%256
 head.writeUInt16LE(1,p+4);head.writeUInt16LE(32,p+6)
 head.writeUInt32LE(buf.length,p+8);head.writeUInt32LE(offset,p+12);offset+=buf.length
 buf.writeUInt32LE(40);buf.writeUInt32LE(n,4);buf.writeUInt32LE(2*n,8)
 buf.writeUInt16LE(1,12);buf.writeUInt16LE(32,14);buf.writeUInt32LE(n*n*4,20)
 for(let j=0;j<n*n;j++){
  const sum=[0,0,0];let count=0
  for(let k=0;k<16;k++){
   const x=(j%n+(k%4+.5)/4)*64/n,y=64-(Math.floor(j/n)+(Math.floor(k/4)+.5)/4)*64/n
   if(Math.hypot(Math.max(0,Math.abs(x-32)-16),Math.max(0,Math.abs(y-32)-16))>16)continue
   const color=shapes.find(s=>inside(s.points,x,y))?.color??[64,29,24]
   for(let c=0;c<3;c++)sum[c]+=color[c]
   count++
  }
  if(!count)buf[40+n*n*4+Math.floor(j/n)*stride+Math.floor(j%n/8)]|=128>>(j%8)
  else for(let c=0;c<3;c++)buf[40+j*4+c]=Math.round(sum[c]/count)
  buf[43+j*4]=Math.round(count*255/16)
 }
 return buf
})
writeFileSync('src-tauri/icons/icon.ico',Buffer.concat([head,...layers]))
