"""Build editable Blender cats and export welded bind-space sculpts for FERRO."""
import argparse
import json
from pathlib import Path
import re
import struct
import bpy
import numpy as np
from Sculpt import ramp

work = Path("work")
catalogue = {i: (name, long == "true", int(colour, 16))
    for i, name, long, colour in re.findall(
        r'\("([^"]+)","([^"]+)",(true|false),0x(\w+),', Path("Breeds.swift").read_text())}
glb = (work/"cat.glb").read_bytes()
length = struct.unpack_from("<I", glb, 12)[0]
scene = json.loads(glb[20:20+length])
def block(i):
    view = scene["bufferViews"][i]
    start = 28+length+view.get("byteOffset",0)
    return glb[start:start+view["byteLength"]]

def coords(p):
    return np.ascontiguousarray(p[:,[0,2,1]]*[1,-1,1],np.float32).ravel()

def breed(p, long, profile):
    skull, ear, tilt, nose, cheeks, neck, torso, length, legs, paw, tail, fur = profile
    x,y,z = p.T
    cx,cy,cz = (.018,.534,.458) if long else (.002,.557,.524)
    u,v,w = x-cx,y-cy,z-cz
    head = ramp(-.177,-.06,v)*ramp(-.235,-.122,w)
    face = head*ramp(-.15,-.045,w)
    ears = ramp(.034,.12,v)*head
    jaw = face*ramp(.002,-.054,v)
    collar = ramp(.285,.43,y)*ramp(.19,.328,z)*(1-head)
    body = ramp(.12,.27,y)*(1-head)*ramp(-.22,-.064,z)
    foot = ramp(.089,.021,y)
    def volume(a,b,c,rx,ry,rz):
        return np.exp(-(((abs(u)-a)/rx)**2+((v-b)/ry)**2+((w-c)/rz)**2))
    cheek = volume(.078,-.027,-.035,.035,.038,.061)
    brow = volume(.041,.019,.001,.031,.011,.036)
    orbit = volume(.035,.001,.006,.014,.011,.022)
    lip = volume(.022,-.048,.033,.019,.015,.028)
    chin = volume(.009,-.071,.018,.038,.015,.038)
    # Continuous bridge from the skull to the nose. Avoid scaling the eyeballs with the muzzle.
    result = p.copy()
    X,Y,Z = result.T
    if not long:
        X += np.tanh(u*90)*(.0038*lip-.003*cheek)-.063*u*jaw
        Y += .0028*brow-.0021*chin+.003*lip
        Z += .004*brow+.0047*lip+.006*chin-.0023*orbit
        Z -= .011*collar*ramp(.3,.456,z)
        X *= 1-.044*collar
        Y += .0038*body*ramp(.37,.45,y)
    X += u*(skull-1)*head+np.tanh(u*60)*.072*(cheeks-1)*cheek
    Z += (nose-1)*.077*face*ramp(-.065,.042,w)
    angle = np.deg2rad(tilt)*ramp(.028,.114,v)
    Y += ears*.081*(ear*np.cos(angle)-1)
    Z += ears*.085*ear*np.sin(angle)
    X += np.tanh(u*70)*ears*(ear-1)*.039
    X += x*((neck-1)*collar+(torso-1)*body)+(x-.069*np.sign(x))*(paw-1)*foot
    Y += (y-.32)*(torso-1)*body*.51 + (legs-1)*np.minimum(.208,y)
    Z += np.clip(z,-.11,.345)*(length-1)*.77
    Z += foot*(paw-1)*(z-np.where(z>.14,.34,-.065))
    return result

def rest_centres(long, profile):
    """Feline bind pose, in FERRO metres (Y up, Z forward)."""
    bind = np.frombuffer(block(5), "<f4").reshape(-1,4,4).transpose(0,2,1)
    p = np.linalg.inv(bind)[:, :3, 3].copy()
    p[12:16] = [[0,.37,.056], [0,.374,.149], [0,.381,.229], [0,.401,.322]]
    p[28] = [0,.43,.35]
    p[29] = [.018,.503,.407] if long else [.002,.518,.458]
    if not long:
        p[30:48] += [-.016,.023,.066]
    for s, rear, blade in [(1,2,16), (-1,7,22)]:
        x = s*.071
        p[rear:rear+3] = ([
            [x,.352,-.084],[x,.183,-.025],[x,.102,-.165 if s>0 else -.142]
        ] if long else [
            [x,.35,-.05],[x,.217,.025],[x,.106,-.104 if s>0 else -.087]
        ])
        if not long:
            p[rear+3:rear+5,2] += .046
        p[blade] = [s*.054,.415,.265]
        p[blade+1] = [s*.068,.34,.342]
        p[blade+2] = [s*.066,.184 if long else .208,.305 if long else .346]
        carpus = [(.059 if s>0 else -.065),.045,.319] if long else [
            (.064 if s>0 else -.059),.057,.364]
        toe = [.059 if s>0 else -.065,.015,.348 if s>0 else .366] if long else [
            .064 if s>0 else -.059,.015,.385 if s>0 else .394]
        # The extra joint in the short coat is a twist helper on the
        # radius. Its two segments stay collinear in the solver.
        p[blade+3] = carpus if long else .22*p[blade+2]+.78*np.array(carpus)
        p[blade+4] = np.mean([carpus,toe],axis=0) if long else carpus
        p[blade+5] = toe
    q = breed(p, long, profile)
    q[50:] = q[50]+(p[50:]-p[50])*profile[10]
    return q


def skeleton(obj, vert, centres=None):
    rig = bpy.data.armatures.new("Squelette")
    arm = bpy.data.objects.new("Praline · armature",rig)
    bpy.context.collection.objects.link(arm)
    arm.show_in_front = False
    arm.display_type = "WIRE"
    bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode='EDIT')
    joints = scene["skins"][0]["joints"]
    nodes = scene["nodes"]
    if centres is None:
        centres = np.linalg.inv(np.frombuffer(block(5),"<f4").reshape(-1,4,4).transpose(0,2,1))[:,:3,3]
    centres = coords(centres).reshape(-1,3)
    bones = []
    for index,node in enumerate(joints):
        bone = rig.edit_bones.new(nodes[node].get("name",str(node)))
        bones.append(bone)
        bone.head = centres[index]
        children = [joints.index(c) for c in nodes[node].get("children",[]) if c in joints]
        tip = centres[{1:12,13:14,15:28}.get(index, children[0])] if children else centres[index]
        bone.tail = tip if np.linalg.norm(tip-centres[index]) > .001 else centres[index]+[0,-.015,0]
    for i,node in enumerate(joints):
        for c in nodes[node].get("children",[]):
            if c in joints:
                child = bones[joints.index(c)]
                child.parent = bones[i]
                child.use_connect = (child.head-bones[i].tail).length < 1.e-6
    names = [b.name for b in bones]
    bpy.ops.object.mode_set(mode='OBJECT')
    for i, name in enumerate(names):
        rig.bones[name]["ferro_index"] = i
    # Quantize only Blender's editable weights. FERRO reads the full precision source.
    groups = [obj.vertex_groups.new(name=n) for n in names]
    weights = np.rint(vert["w"]*128).astype(int)
    ix,slot = np.nonzero(weights)
    codes = vert["j"][ix,slot].astype(int)*129+weights[ix,slot]
    order = np.argsort(codes)
    for indices in np.split(order,np.flatnonzero(np.diff(codes[order]))+1):
        bone,value = divmod(int(codes[indices[0]]),129)
        groups[bone].add(ix[indices].tolist(),value/128,'REPLACE')
    obj.parent = arm
    obj.modifiers.new("Articulations","ARMATURE").object = arm
    bpy.context.view_layer.objects.active = obj

def expressions(p,long):
    cx,cy,cz = (.018,.534,.458) if long else (.002,.557,.524)
    u,v,w = (p-[cx,cy,cz]).T
    head = ramp(-.15,-.05,w)
    for side, label in ((1,"G"),(-1,"D")):
        lid = np.exp(-((u-side*.035)/.021)**2-(v/.014)**2-(w/.039)**2)
        yield "Paupière "+label, p+np.outer(lid*np.tanh(v*160),[0,-.009,0])
        ear = ramp(.034,.113,v)*head*ramp(.003,.051,u*side)
        yield "Oreille "+label,p+np.outer(ear,[side*.027,-.042,-.047])
    yield "Feulement",p+np.outer(head*ramp(-.048,-.072,v)*ramp(-.134,-.088,v),[0,-.025,-.006])
    yield "Joues",p+np.outer(head*np.exp(-((v+.042)/.021)**2),[0,.006,.008])
    yield "Nuque",p+np.outer(np.exp(-((v+.081)/.055)**2-((w+.19)/.069)**2-(u/.061)**2),[0,.043,.012])

def build(long, breeds, save):
    vert = np.frombuffer(block(3) if long else (work/"domestic.verts").read_bytes(),
                         [('a','<f4',8),('j','u1',4),('w','<f4',4)])
    corners = np.frombuffer(block(4) if long else (work/"domestic.indices").read_bytes(),"<u4")
    raw = vert["a"][:,:3]
    p, unique, expand = np.unique(raw,axis=0,return_index=True,return_inverse=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mesh = bpy.data.meshes.new("Pelage")
    obj = bpy.data.objects.new("Praline",mesh)
    bpy.context.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    mesh.vertices.add(len(p))
    mesh.vertices.foreach_set("co",coords(p))
    if save:
        loops = expand[corners].astype("i4")
        mesh.loops.add(len(loops))
        mesh.loops.foreach_set("vertex_index",loops)
        mesh.polygons.add(len(loops)//3)
        mesh.polygons.foreach_set("loop_start",np.arange(0,len(loops),3,dtype="i4"))
        mesh.update(calc_edges=True)
        mesh.polygons.foreach_set("use_smooth",np.ones(len(loops)//3,dtype=bool))
        uv = vert["a"][corners,6:].copy()
        uv[:,1] = 1-uv[:,1]
        mesh.uv_layers.new(name="Pelage").uv.foreach_set("vector",uv.ravel())
        skeleton(obj,vert[unique])
        mat = bpy.data.materials.new("Pelage")
        mesh.materials.append(mat)
        mat.use_nodes = True
        nodes = mat.node_tree.nodes
        photo = nodes.new("ShaderNodeTexImage")
        texture = work/"domestic.jpg"
        if long:
            texture = work/"maine.jpg"
            texture.write_bytes(block(1))
        photo.image = bpy.data.images.load(str(texture.resolve()))
        photo.image.pack()
        photo.location = (-640,320)
        mix = nodes.new("ShaderNodeMixRGB")
        mix.location = (-310,320)
        mix.blend_type = "COLOR"
        mat.node_tree.links.new(photo.outputs["Color"],mix.inputs[1])
        mat.node_tree.links.new(mix.outputs[0],nodes["Principled BSDF"].inputs["Base Color"])
        for screen in bpy.data.screens:
            for area in screen.areas:
                if area.type == 'VIEW_3D':
                    region = area.spaces.active.region_3d
                    region.view_distance, region.view_location = 1.65,(0,0,.33)
                    area.spaces.active.shading.color_type = "TEXTURE"
    for id, profile in breeds:
        title, _, color = catalogue[id]
        art = breed(p,long,profile)
        mesh.vertices.foreach_set("co",coords(art))
        sculpt = np.empty_like(p)
        mesh.vertices.foreach_get("co",sculpt.ravel())
        delta = (sculpt[expand][:,[0,2,1]]*[1,1,-1]-raw)*32767
        assert np.isfinite(delta).all() and np.abs(delta).max()<32767
        # The tail, whiskers and fibres are procedural in Metal.
        with (work/"Studio"/(id+".form")).open("wb") as file:
            np.asarray([profile[10],profile[11],profile[3],profile[8]],'<f4').tofile(file)
            np.rint(delta).astype("<i2").tofile(file)
        if save:
            obj.name = mesh.name = title
            tint = [((color >> shift & 255)/255)**2.2 for shift in (16,8,0)]+[1.]
            mat.diffuse_color = mix.inputs[2].default_value = tint
            mix.inputs[0].default_value = .73 if id=="Roux" else 0 if id=="Maine" else .91
            for key, value in zip("crâne oreilles inclinaison museau joues cou buste longueur pattes pieds queue poil".split(),profile):
                obj[key] = value
            mask = (vert["j"][unique]>=50).astype(float)
            strength = (mask*vert["w"][unique]).sum(axis=1)
            art += (art-[0,.36,-.117])*strength[:,None]*(profile[10]-1)
            mesh.vertices.foreach_set("co",coords(art))
            mesh.update()
            obj.shape_key_add(name="Base")
            for label, sculpted in expressions(art,long):
                shape = obj.shape_key_add(name=label,from_mix=False)
                shape.data.foreach_set("co",coords(sculpted))
            bpy.context.view_layer.update()
            bpy.ops.wm.save_as_mainfile(filepath=str((work/"Chats"/(id+".blend")).resolve()),copy=True,compress=True)
            obj.shape_key_clear()
        print(id,len(p),"sommets",flush=True)

if __name__=="__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("--save",action="store_true")
    cli.add_argument("cats",nargs="*")
    args = cli.parse_args()
    profiles = {i:list(map(float,row)) for i,*row in (l.split() for l in Path("Morphology.tsv").read_text().splitlines())}
    assert args.cats or profiles.keys()==catalogue.keys()
    (work/"Studio").mkdir(exist_ok=True)
    if args.save:
        (work/"Chats").mkdir(exist_ok=True)
        bpy.context.preferences.filepaths.save_version = 0
    for long in (False,True):
        group = [(i,profiles[i]) for i in args.cats or catalogue if catalogue[i][1] == long]
        if group: build(long,group,args.save)
