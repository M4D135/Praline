"""Blender head and neck modelling in the neutral bind pose, with editable shape keys."""
from pathlib import Path
import numpy as np
import bpy

def ramp(lo,hi,x):
    k = np.clip((x-lo)/(hi-lo),0.,1.)
    return k*k*(3-2*k)

def sculpt(points, normals, triangles, uv, image):
    # The GLB repeats vertices along UV seams. Smooth one connected manifold
    # and keep the UV indices on face corners so no seam can open during posing.
    _, source, expand = np.unique(points,axis=0,return_index=True,return_inverse=True)
    corners = np.frombuffer(triangles,"u4")
    points = points[source]
    normals = normals[source]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mesh = bpy.data.meshes.new("Gouttière · maillage UV")
    obj = bpy.data.objects.new("Praline · gouttière",mesh)
    bpy.context.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    def coords(p):
        return np.ascontiguousarray(p[:,[0,2,1]]*[1,-1,1],np.float32).ravel()
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co",coords(points))
    faces = expand[corners].astype("i4")
    mesh.loops.add(len(faces))
    mesh.loops.foreach_set("vertex_index",faces)
    mesh.polygons.add(len(faces)//3)
    mesh.polygons.foreach_set("loop_start",np.arange(0,len(faces),3,dtype="i4"))
    mesh.update(calc_edges=True)
    mesh.polygons.foreach_set("use_smooth",np.ones(len(faces)//3,dtype=bool))
    texture = mesh.uv_layers.new(name="Pelage")
    uvs = uv[corners].copy()
    uvs[:,1] = 1-uvs[:,1]
    texture.uv.foreach_set("vector",uvs.ravel())
    obj.shape_key_add(name="Base")
    def key(name,p):
        shape = obj.shape_key_add(name=name,from_mix=False)
        shape.data.foreach_set("co",coords(p))
        shape.value = 1
        return shape
    X,Y,Z = points.T
    # Undo the turn in the scanned tabby at the neck instead of rotating the cheeks with the shoulders.
    collar = ramp(.338,.463,Y)*ramp(.235,.34,Z)
    angle = -.83*collar
    x = (X-.012)*np.cos(angle)+(Z-.458)*np.sin(angle)+.012-.007*collar
    z = (Z-.458)*np.cos(angle)-(X-.012)*np.sin(angle)+.458-.017*collar
    y = Y+.025*collar
    skull = np.stack([x,y,z],axis=1)
    key("Axe du cou",skull)
    # Coupled facial volumes. Leave the eye plane fixed and taper the bridge into the nose leather.
    face = ramp(.37,.451,z)*ramp(.447,.496,y)
    def pad(cx,cy,cz,sx,sy,sz):
        return np.exp(-((abs(x)-cx)/sx)**2-((y-cy)/sy)**2-((z-cz)/sz)**2)
    cheek = pad(.079,.526,.496,.04,.047,.075)
    muzzle = pad(.024,.509,.559,.024,.021,.029)
    chin = pad(0,.485,.553,.052,.022,.046)
    eye = pad(.033,.557,.535,.019,.016,.027)
    brow = pad(.041,.578,.532,.036,.014,.036)
    crown = pad(.032,.606,.462,.072,.032,.088)
    ear = ramp(.589,.675,y)*collar
    narrow = ramp(.435,.49,y)*(1-ramp(.49,.54,y))*collar
    shape = np.zeros_like(points)
    shape[:,0] = np.sign(x)*(.014*cheek+.005*muzzle-.014*ear)-x*.10*narrow
    shape[:,1] = .008*crown-.005*chin+.003*brow+.008*ear
    shape[:,2] = .009*cheek+.008*muzzle+.007*chin-.008*eye+.005*brow-.012*face*ramp(.54,.57,z)-.009*ear
    # The crown is a little wider than the jaw. Pull the neck in behind the jaw.
    shape[:,0] += .06*x*collar
    shape[:,2] -= .017*narrow
    key("Arcades, museau et joues",points+shape)
    # Centre the throat below the skull. The scan had a lateral fold behind
    # the right cheek where the animal originally looked over its shoulder.
    neck = ramp(.31,.43,y)*(1-ramp(.453,.54,y))*ramp(.218,.36,z)
    excess = ramp(.033,.135,x)*ramp(.257,.338,z)*(1-ramp(.42,.51,z))
    correction = np.zeros_like(points)
    correction[:,0] -= neck*(.016 + .052*excess) + .015*neck*x
    correction[:,2] -= .039*neck*ramp(.36,.5,z)*(1-ramp(.434,.485,y))
    correction[:,0] -= .010*neck*np.tanh(x*16)
    correction[:,1] -= .012*neck*excess
    key("Attache du crâne et gorge",points+correction)
    final = skull+shape
    skin = obj.vertex_groups.new(name="Gorge")
    strip = (Y>.325)&(Y<.471)&(Z>.23)
    skin.add(np.flatnonzero(strip).tolist(),1.,'REPLACE')
    mod=obj.modifiers.new("Lissage de la gorge","SMOOTH")
    mod.vertex_group=skin.name
    mod.factor=.68
    mod.iterations=14
    bpy.context.view_layer.update()
    deps=bpy.context.evaluated_depsgraph_get()
    eval_obj=obj.evaluated_get(deps)
    baked=eval_obj.to_mesh()
    def read(attr):
        result=np.empty(points.shape,"f4")
        baked.vertices.foreach_get(attr,result.ravel())
        return result[:,[0,2,1]]*[1,1,-1]
    final=read("co")
    ns=read("normal")
    if np.mean((ns*normals).sum(axis=1))<0: ns=-ns
    ns=np.where((collar>0)[:,None],ns,normals)
    eval_obj.to_mesh_clear()
    # Keep an editable local Blender document with the original UVs packed.
    color=bpy.data.images.load(str(image.resolve()))
    color.pack()
    material=bpy.data.materials.new(name="Tabby · roux")
    material.use_nodes=True
    nodes=material.node_tree.nodes
    links=material.node_tree.links
    tex=nodes.new("ShaderNodeTexImage")
    tex.image=color
    tex.location=(-670,260)
    dye=nodes.new("ShaderNodeValToRGB")
    dye.location=(-350,260)
    dye.color_ramp.elements[0].color=(.19,.042,.007,1.)
    dye.color_ramp.elements[1].color=(1.,.98,.89,1.)
    dye.color_ramp.elements.new(.29).color=(.77,.265,.046,1.)
    dye.color_ramp.elements.new(.6).color=(1.,.61,.28,1.)
    links.new(tex.outputs["Color"],dye.inputs["Fac"])
    links.new(dye.outputs["Color"],nodes.get("Principled BSDF").inputs["Base Color"])
    obj.data.materials.append(material)
    bpy.context.preferences.filepaths.save_version=0
    bpy.ops.wm.save_as_mainfile(filepath=str(Path("work/Praline.blend").resolve()),compress=True)
    return final[expand],ns[expand]
