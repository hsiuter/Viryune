// A new game may use "auto" only when Viryune found an output it can keep muted.
export const initialRoute=(profile,preview,autoId)=>
  preview?'off':profile.saved?profile.endpoint:autoId?'auto':'off'
// "auto" is resolved again by the native side on every start.
export const routeDevice=(devices,route,autoId)=>
  devices.find(d=>d[1]===(route==='auto'?autoId:route))

export function decodeProfile(row) {
  const [type,sender,endpoint,gain,x,y,scale,mirror,flip,hidden,muted,height,fps,follow,chroma,strength]=row.split('\t')
  return {
    saved:type==='saved', temporary:type==='temporary',
    sender:sender??'', endpoint:endpoint??'off',
    height:Number(height??720), fps:Number(fps??30),
    gain:Number(gain??80), x:Number(x??1060), y:Number(y??500), scale:Number(scale??62),
    follow:follow!=='false', chroma:chroma??'', strength:Number(strength??30),
    flags:{2:hidden==='true',3:mirror==='true',4:flip==='true',7:muted==='true'}
  }
}
