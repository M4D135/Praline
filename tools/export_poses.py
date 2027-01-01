"""Convert the original offline rig and poses into portable assets for both Rust clients."""
from pathlib import Path
src=Path('Render.swift').read_text()
def block(a,b):
 return src[src.index(a):src.index(b,src.index(a))]
Path('.build/export').mkdir(parents=True,exist_ok=True)
out=block('import Accelerate','#if BAKE')+'''let models=URL(fileURLWithPath:CommandLine.arguments[1])
let dir=URL(fileURLWithPath:CommandLine.arguments[2])
let live=true
'''+block('let file =','let gpu =')+block('let clips = [','#if BAKE')
out+='''func frame(_ name: String,_ phase: Float,_ shortHair:Bool,_ motion:Motion?)->Data {
    let angle: Float=0.29
    let width=768, height=768
'''+block('    let state = motion?.pose','    let commands = queue').replace('    sculpture.select(style.id, count: vertices.length / 52)','')
out+='\n'.join(l for l in block('    let roll = name == "sleep"','    let parameters = [').splitlines() if 'enc.' not in l and 'let m = sculpture' not in l)
out+="""
    var bytes = bones.withUnsafeBytes { Data($0) }
    bytes.append([camera,expression,Vector(floorY,state.bodyOffset,rotation,roll),Vector(tongue,snarl,claws,motion?.extent ?? 0)].withUnsafeBytes{Data($0)})
    precondition(bytes.count==61*64-192)
    return bytes
}
for (view,suffix) in [(1,"jpg"),(3,"verts"),(4,"indices")] {
    try block(view).write(to:dir.appendingPathComponent("Maine."+suffix))
    try Data(contentsOf:models.appendingPathComponent("domestic."+suffix)).write(to:dir.appendingPathComponent("Roux."+suffix))
}
var catalog=[[String:Any]]()
for c in Coat.allCases {
    let d=c.traits.settings
    catalog.append(["id":c.id,"title":c.title,"body":c.body,"color":c.coat,"eyes":c.eyes,"pattern":c.pattern.rawValue,"ears":c.ears.rawValue,"description":c.traits.rawValue,"activity":d.activity,"affection":d.affection,"play":d.playfulness])
}
try JSONSerialization.data(withJSONObject:catalog,options:[.sortedKeys,.prettyPrinted]).write(to:dir.appendingPathComponent("cats.json"))
for short in [false,true] {
 var out=Data()
 var ranges=[String:[Int]]()
 for clip in clips.keys.sorted() {
    let touch=["swat","catch","reach","recoil","arch","nuzzle","jump","bound","launch","land"].contains(clip)
    let variants = touch ? 5 : 1
    let count = min(90,clips[clip]!)
    ranges[clip]=[out.count/3712,count,variants]
    for v in 0..<variants {
        var actor=Animator()
        for i in 0..<count {
            let t=Float(i)/Float(count-1)
            let y:Float=clip=="reach" ? 91 : clip=="catch" ? 17 : 42
            let action=actor.sample(clip,phase:t,short:short,point:[48,y],rubbing:clip=="nuzzle" || clip=="arch",now:Double(i)/45,gesture:Gesture.allCases[v],slope:[0,0.5,1.1,-0.5,-1.1][v],spring:v==0 ? 0.3 : 0.8)
            out.append(frame(clip,t,short,action))
        }
    }
 }
 let name = short ? "Roux" : "Maine"
 try out.write(to:dir.appendingPathComponent(name+".skel"))
 try JSONSerialization.data(withJSONObject:ranges,options:[.sortedKeys]).write(to:dir.appendingPathComponent("motion.json"))
 print(name,out.count)
}
"""
Path('.build/export/main.swift').write_text(out)
