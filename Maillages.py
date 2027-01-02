"""Build separate, editable Blender surfaces and export FERRO skin streams.

Run from the repository root, after the pose and Studio export. Keep the
transfer map per corner so an artist can sculpt the welded surface, save,
then use --from-blend to send its actual coordinates back to FERRO.
"""
import argparse
import ctypes
import json
from pathlib import Path
import struct
import subprocess
import time

import bpy
import meshoptimizer
import numpy as np
from Atelier import coords, expressions, skeleton, ramp, rest_centres

VERTEX = np.dtype([("a", "<f4", 8), ("j", "u1", 4), ("w", "<f4", 4)])
CHANNEL = "FERRO_source"


def anatomy(p, profile, cat):
    skull, ear, tilt, nose, cheeks, neck, torso, length, legs, paw, tail, fur = profile
    long = cat["body"] == "Maine"
    ginger = cat["id"] == "Roux"
    x, y, z = p.T
    cx, cy, cz = (.018, .534, .458) if long else (.002, .557, .524)
    u, v, w = x-cx, y-cy, z-cz
    side = np.tanh(67*u)
    def pad(a, b, c, rx, ry, rz):
        return np.exp(-(((abs(u)-a)/rx)**2+((v-b)/ry)**2+((w-c)/rz)**2))
    q = p.copy()
    X, Y, Z = q.T
    # Two distinct whisker pads, a central philtrum, chin and nasal break.
    # Leave orbital rims fixed to keep the lids registered to the eyes.
    muzzle = pad(.021, -.048, .027, .018, .017, .031)
    chin = pad(0, -.076, .012, .032, .014, .029)
    lip = pad(0, -.052, .032, .006, .012, .021)
    stop = pad(0, .009, .004, .016, .017, .024)
    temple = pad(.075, .011, -.045, .031, .049, .061)
    jowl = pad(.061, -.036, -.024, .031, .033, .045)
    strength = 1. if ginger else (.47 if long else .76)
    X += strength*side*(.0049*muzzle+.0042*cheeks*jowl+.0035*skull*temple)
    Y += strength*(.0017*muzzle-.003*chin-.0018*jowl)
    Z += strength*(nose*(.0058*muzzle+.003*chin)-.0028*lip-.003*stop)
    if ginger:
        # Short-haired domestic. Round occiput and broad ear bases, soft
        # inner ear arc rather than the tall, straight longhair silhouette.
        crown = pad(.033, .052, -.044, .058, .047, .065)
        pinna = ramp(.034, .099, v)*ramp(-.134, -.065, w)
        X += .004*side*crown + .008*side*pinna
        Y += .003*crown - .009*pinna
        Z -= .004*pinna
    # Route each blade over the rib cage. Narrow the throat towards the
    # mandible, roll the shoulder into a recessed elbow, keep soles fixed.
    blade = np.exp(-((z-.254+.45*(y-.345))/.071)**2-((y-.345)/.084)**2)
    elbow = np.exp(-((z-.293)/.059)**2-((y-.209)/.064)**2)
    throat = np.exp(-((z-.375)/.059)**2-((y-.393)/.063)**2)
    carpus = np.exp(-((y-.092)/.043)**2)*ramp(.18, .27, z)
    thigh = np.exp(-((z+.068)/.097)**2-((y-.274)/.112)**2)
    flank = ramp(.027, .085, abs(x))
    X += np.tanh(x*48)*flank*(.006*blade*torso-.004*elbow+.005*thigh)
    X -= x*.057*throat/neck
    Y += (.004*blade-.005*throat-.004*elbow)*ramp(.055, .185, y)
    Z += strength*(-.009*throat-.009*elbow+.004*carpus*legs)
    if not long:
        # Keep a fleshy curve from the lower jaw to the sternum. Sweep
        # along the oblique axis so the throat survives a deep head turn.
        lengthwise = .74*(y-.37)+.67*(z-.32)
        radial = .74*(z-.32)-.67*(y-.37)
        bib = np.exp(-((lengthwise-.075)/.093)**2)*ramp(-.065, .038, radial)
        mane = np.exp(-((lengthwise-.068)/.083)**2)*ramp(-.037, -.114, radial)
        mass = 1. if ginger else .73
        Z += mass*(.026*bib-.008*mane)
        Y += mass*(-.022*bib+.013*mane)
        X += mass*x*(.097*bib+.062*mane)
    return forequarters(q, long, legs)


def landmarks(p, long, legs):
    x, y, z = p.T
    # Invert the leg-length displacement before locating the elbow. Both
    # armatures share a shoulder pivot but differ at the wrist and jaw.
    y = y - (legs-1)*np.minimum(y/legs, .208)
    if long:
        z = z + .041 - .018*ramp(.28, .36, y)
        y = y + .024*ramp(.035, .175, y)
    return x, y, z


def forequarters(q, long, legs):
    """Sculpt in a common anatomical frame, keeping breed proportions."""
    x, y, z = landmarks(q, long, legs)
    side = np.tanh(x*68)
    upper = ramp(.195, .285, z)*ramp(.415, .275, y)
    limb = upper*ramp(.266, .195, y)
    wrist = np.exp(-((y-.084)/.058)**2)
    elbow = np.exp(-((y-.199)/.046)**2)
    # The ulna is widest by the elbow, the toes fan out below the carpus.
    shaft = limb*ramp(.033, .089, y)
    axis = .369-.041*ramp(.085, .231, y)
    breadth = .069+.008*elbow
    X, Y, Z = q.copy().T
    X -= (x-side*breadth)*shaft*(.14+.055*wrist)
    Z -= (z-axis)*shaft*(.139+.086*elbow)
    Z -= .007*elbow*limb
    pad = limb*ramp(.059, .023, y)*ramp(.366, .413, z)
    digit = x-side*.068
    X += digit*pad*.09
    Y -= pad*.004*ramp(.002, .025, y)
    Z += pad*(.0038-.006*ramp(.01, .034, abs(digit)))
    # Sculpt two mobile shoulder caps around a single fixed sternum.
    # The axillary fold sweeps back onto the ribs, clear of the elbow.
    outer = ramp(.028, .092, abs(x))
    hollow = np.exp(-((y-.223)/.052)**2-((z-.25)/.057)**2)
    blade = np.exp(-((z-.282+.46*(y-.332))/.067)**2-((y-.357)/.084)**2)
    X += side*outer*(.003*blade-.007*hollow)
    Y += .019*hollow*(1.-.63*outer)
    Z += upper*(.008*outer*ramp(.21, .312, y)-.009*(1.-outer))
    # Round off the ridge above the triceps. Fill the shallow groove
    # behind the shoulder without thickening the lower forearm.
    triceps = np.exp(-((z-.254)/.063)**2-((y-.31)/.069)**2)
    X += .004*side*outer*triceps
    Y += .005*triceps
    # Continue the dorsal line into the occiput. Taper the white bib
    # towards the mandible instead of leaving a shelf behind the jaw.
    crest = np.exp(-((z-.267)/.087)**2-((y-.475)/.068)**2)
    throat = np.exp(-((z-.409)/.052)**2-((y-.377)/.062)**2)
    occiput = np.exp(-((z-.342)/.047)**2-((y-.539)/.053)**2)
    Y += -.016*crest+.002*occiput+.007*throat
    Z -= .004*crest+.021*throat
    X += x*(.072*crest-.075*throat)
    return np.column_stack((X, Y, Z))


def foreleg_weights(skin, p, long, legs):
    # Repaint on the welded rest surface. Both UV copies must have exactly
    # the same influences. The elbow flexes at y=.208, not at the armpit.
    x, y, z = landmarks(p, long, legs)
    patch = ramp(.174, .254, z)*ramp(.42, .349, y)*ramp(.023, .054, y)
    keep = patch > 0
    x, y, z = x[keep], y[keep], z[keep]
    front = ramp(.192, .279, z)
    outside = ramp(.017, .077, abs(x))
    upper = ramp(.395, .245, y)*outside
    free = ramp(.244, .166, y)
    leg = front*(upper+(1-upper)*free)*ramp(.003, .037, abs(x))
    # The long bib hangs between the legs. Its inner edge stays with
    # the sternum as each humerus swings past it.
    if long:
        leg *= 1-ramp(.136, .208, y)*ramp(.071, .024, abs(x))
    radius = ramp(.247, .169, y)
    toes = ramp(.081, .037, y)
    joint = np.where(x < 0, 23, 17)
    # Interpolate just the boundary of the painted region into the
    # original spine and foot weights. Keep at most four influences.
    ids = np.column_stack((np.full(len(x),15), joint, joint+1, joint+(4 if long else 3)))
    weights = np.column_stack((1-leg, leg*(1-radius), leg*radius*(1-toes), leg*radius*toes))
    mix_skin(skin, keep, ids, weights, patch[keep, None])


def mix_skin(skin, keep, ids, weights, mix):
    n = len(weights)
    combined = np.zeros((n, 55), 'f4')
    row = np.arange(n)[:, None]
    np.add.at(combined, (row, skin["j"][keep]), skin["w"][keep]*(1-mix))
    np.add.at(combined, (row, ids), weights*mix)
    ids = np.argsort(-combined, axis=1)[:, :4]
    w = combined[row, ids]
    skin["j"][keep] = ids
    skin["w"][keep] = w/w.sum(axis=1, keepdims=True)


def surface(v, faces, p, profile, cat):
    # Rebuild connectivity on the *sculpted* surface. The error metric
    # includes UVs, shading normals, and the animated fine features.
    x, y, z = p.T
    detail = ramp(.407, .51, y)*ramp(.218, .385, z) + ramp(.08, .022, y)
    attr = np.ascontiguousarray(np.column_stack((v["a"][:, 3:8], detail)), "f4")
    weights = np.array([.007]*3+[.09, .09, .028], "f4")
    target = int(166000 * (.45*profile[0]+.25*profile[9]+.30*profile[11]))
    if cat["id"] in ("Roux", "Maine"):
        target = 418000 if cat["id"] == "Roux" else 267000
    out = np.empty_like(faces)
    # Version 0.2.30a0 leaves the native float argument untyped on ARM64.
    count = meshoptimizer.simplify_with_attributes(
        out, faces, np.ascontiguousarray(p), attr, weights,
        target_index_count=min(3*target, len(faces)), target_error=ctypes.c_float(.003))
    # Weld the UV seams in Blender. Keep separate skin corners for the GPU.
    src = out[:count]
    used, remap = np.unique(src, return_inverse=True)
    points, first, weld = np.unique(p[used], axis=0, return_index=True, return_inverse=True)
    # Set the four soles on Blender's z=0 plane in the rest pose.
    # Taper the correction out before each wrist or hock.
    x, y, z = points.T
    for sign in (-1, 1):
        for front in (False, True):
            foot = (x*sign > 0) & ((z > .16) == front) & (y < .081)
            y[foot] -= y[foot].min()*ramp(.081, .016, y[foot])
    loops = weld[remap].reshape(-1, 3)
    keep = (loops != np.roll(loops, 1, axis=1)).all(axis=1)
    loops = loops[keep].astype("i4").ravel()
    src = src.reshape(-1, 3)[keep].astype("i4").ravel()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    mesh = bpy.data.meshes.new(cat["title"])
    obj = bpy.data.objects.new(cat["title"], mesh)
    bpy.context.collection.objects.link(obj)
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", coords(points))
    mesh.loops.add(len(loops))
    mesh.loops.foreach_set("vertex_index", loops)
    mesh.polygons.add(len(loops)//3)
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(loops), 3, dtype="i4"))
    mesh.attributes.new(CHANNEL, 'INT', 'CORNER').data.foreach_set("value", src)
    uv = v["a"][src, 6:].copy()
    uv[:, 1] = 1-uv[:, 1]
    mesh.uv_layers.new(name="Pelage").uv.foreach_set("vector", uv.ravel())
    mesh.validate(clean_customdata=False)
    mesh.update(calc_edges=True)
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
    # Relax uneven edges at the throat, scapula and elbows only. Never
    # smooth the eyelids, pads or the thin double-sided ear rims.
    _, y, z = points.T
    influence = ramp(.105, .238, y)*ramp(.505, .397, y)*ramp(.104, .224, z)
    group = obj.vertex_groups.new(name="Épaules et encolure")
    for step in range(1, 17):
        group.add(np.where(np.rint(influence*16) == step)[0].tolist(), step/16, "REPLACE")
    smooth = obj.modifiers.new("Galbe des épaules", "SMOOTH")
    smooth.vertex_group, smooth.factor, smooth.iterations = group.name, .55, 6
    bpy.ops.object.modifier_apply(modifier=smooth.name)
    obj["Praline"] = cat["id"]
    return obj, used[first]


def positions(mesh):
    arr = np.empty((len(mesh.vertices), 3), "f4")
    mesh.vertices.foreach_get("co", arr.ravel())
    return arr[:, [0, 2, 1]] * np.array([1, 1, -1], "f4")


def studio(obj, source, v, offsets, cat, root, profile):
    legs = profile[8]
    p = positions(obj.data)
    long = cat["body"] == "Maine"
    skin = v[source].copy()
    foreleg_weights(skin, p, long, legs)
    # The short coat uses FERRO's procedural neck. Give the edit rig the
    # same two successive rotations instead of attaching skull to chest.
    if not long:
        _, y, z = skin["a"][:, :3].T
        mask = ramp(.338, .495, y)*ramp(.202, .351, z)
        _, y, z = p.T
        along = .74*(y-.37)+.67*(z-.32)
        a = .14*mask + .86*ramp(-.035, .187, along)*ramp(.142, .266, z)*ramp(.254, .35, y)
        sel = a > 0
        # Keep the moving blades underneath the lower cervical rings,
        # just as in the dual-quaternion pass in chat.metal.
        ring = a[sel]
        mix = np.minimum(2*ring, 1)
        head = np.maximum(2*ring-1, 0)
        weights = np.column_stack((1-head, head))
        mix_skin(skin, sel, np.array([28, 29]), weights, mix[:, None])
    skeleton(obj, skin, rest_centres(long, profile))
    obj.parent.name = "Praline · "+cat["id"]
    obj.modifiers[-1].use_deform_preserve_volume = True
    obj.shape_key_add(name="Base")
    for label, sculpted in expressions(p, long):
        obj.shape_key_add(name=label, from_mix=False).data.foreach_set("co", coords(sculpted))
    for k, label in enumerate(["Mince", "Rond"], 1):
        sculpted = p+offsets[source, k]/32767.
        obj.shape_key_add(name=label, from_mix=False).data.foreach_set("co", coords(sculpted))
    mat = bpy.data.materials.new("Pelage")
    obj.data.materials.append(mat)
    nodes = mat.node_tree.nodes
    photo = nodes.new("ShaderNodeTexImage")
    photo.image = bpy.data.images.load(str((root/(cat["body"]+".jpg")).resolve()))
    photo.image.pack()
    photo.location = (-640, 320)
    mix = nodes.new("ShaderNodeMixRGB")
    mix.location, mix.blend_type = (-310, 320), "COLOR"
    mat.node_tree.links.new(photo.outputs["Color"], mix.inputs[1])
    mat.node_tree.links.new(mix.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
    tint = [((cat["color"] >> k & 255)/255)**2.2 for k in (16, 8, 0)]+[1.]
    mat.diffuse_color = mix.inputs[2].default_value = tint
    mix.inputs[0].default_value = {"Roux": .73, "Maine": 0.}.get(cat["id"], .91)
    finish(obj, cat["id"])


def finish(obj, name):
    # Blender 5.3 creates relative keys at full value. Start on the
    # neutral surface: no simultaneous blink, hiss or body conditions.
    for key in list(obj.data.shape_keys.key_blocks)[1:]:
        key.value = 0.
    obj.active_shape_key_index = 0
    material = obj.data.materials[0]
    nodes = material.node_tree.nodes
    links = material.node_tree.links
    bsdf = nodes.get("Principled BSDF")
    bsdf.inputs["Roughness"].default_value = .83
    bsdf.inputs["Sheen Weight"].default_value = .17
    if name == "Roux":
        # Approximate the real-time ginger ramp in Blender's linear space.
        tex = next(n for n in nodes if n.type == 'TEX_IMAGE')
        ramp_node = nodes.new("ShaderNodeValToRGB")
        ramp_node.location = (-612, 32)
        values = ramp_node.color_ramp.elements
        values[0].color, values[1].color = (.008,.003,.001,1.), (1.,.945,.84,1.)
        for t, rgb in [(.012,(.18,.047,.013)), (.093,(.572,.181,.045)),
                       (.242,(.806,.331,.115)), (.46,(.94,.595,.302)),
                       (.7,(.986,.874,.701))]:
            values.new(t).color = (*rgb, 1.)
        tex.location = (-1010, 170)
        links.new(tex.outputs["Color"], ramp_node.inputs["Fac"])
        links.new(ramp_node.outputs["Color"], bsdf.inputs["Base Color"])
        bump = nodes.new("ShaderNodeBump")
        bump.location = (-292, -243)
        bump.inputs["Strength"].default_value = .19
        bump.inputs["Distance"].default_value = .00095
        links.new(tex.outputs["Color"], bump.inputs["Height"])
        links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                space = area.spaces.active
                space.region_3d.view_distance, space.region_3d.view_location = 1.58, (0, 0, .33)
                space.shading.color_type = "TEXTURE"
                if name == "Roux":
                    space.shading.type = "MATERIAL"
                space.overlay.show_overlays = False
    bpy.context.view_layer.update()


def export_rig(obj, cat, root):
    bones = sorted(obj.parent.data.bones, key=lambda b: b["ferro_index"])
    if [b["ferro_index"] for b in bones] != list(range(55)):
        raise ValueError("Armature incomplète")
    parents = [b.parent["ferro_index"] if b.parent else -1 for b in bones]
    pivots = np.array([[x,z,-y] for x,y,z in (b.head_local for b in bones)])
    if not np.isfinite(pivots).all() or any(
            not 0 <= j < i or np.linalg.norm(pivots[i]-pivots[j]) < .001
            for i,j in enumerate(parents) if i):
        raise ValueError("Chaîne osseuse invalide")
    dest = root/"Skeletons"/(cat["id"]+".rig")
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(".tmp")
    # The reference belongs to the clip library, never to a live breed.
    # Editing Roux.blend must not move all the short-haired cats.
    neutral = [1.,1.,0.]+[1.]*9
    base = rest_centres(cat["body"] == "Maine", neutral).astype(float)
    tmp.write_text(json.dumps(dict(id=cat["id"], body=cat["body"], parents=parents,
                                   reference=base.round(6).tolist(),
                                   pivots=pivots.round(6).tolist())))
    tmp.replace(dest)


def export(obj, cat, root, v, offsets, legs):
    export_rig(obj, cat, root)
    mesh = obj.data
    if obj["Praline"] != cat["id"] or len(mesh.loops) != 3*len(mesh.polygons):
        raise ValueError("Surface triangulée incorrecte")
    source = np.empty(len(mesh.loops), "i4")
    mesh.attributes[CHANNEL].data.foreach_get("value", source)
    loops = np.empty_like(source)
    mesh.loops.foreach_get("vertex_index", loops)
    used, first, indices = np.unique(source, return_index=True, return_inverse=True)
    if source.min() < 0 or source.max() >= len(v) or not np.array_equal(loops[first][indices], loops):
        raise ValueError("Correspondance de sommets invalide")
    points = positions(mesh)[loops[first]]
    skin = v[used]
    foreleg_weights(skin, points, cat["body"] == "Maine", legs)
    shape = offsets[used]
    delta = (points-skin["a"][:, :3])*32767
    if not np.isfinite(delta).all() or abs(delta).max() >= 32767:
        raise ValueError("Sculpture hors limites")
    shape[:, 0] = np.rint(delta)
    # Base xyz stay in the reference frame for fur, procedural masks and
    # joints. The first signed triple reconstructs the Blender rest surface.
    dest = root/"Meshes"/(cat["id"]+".mesh")
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(".tmp")
    with tmp.open("wb") as file:
        file.write(struct.pack("<4s8s8sII", b"PRM1", cat["id"].encode(), cat["body"].encode(),
                               len(skin), len(indices)))
        skin.tofile(file)
        indices.astype("<u4").tofile(file)
        shape.tofile(file)
    tmp.replace(dest)
    return len(mesh.vertices), len(indices)//3, dest.stat().st_size


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("--data", type=Path, default=Path(".build/data"))
    cli.add_argument("--blends", type=Path)
    cli.add_argument("--from-blend", action="store_true")
    cli.add_argument("cats", nargs="*")
    args = cli.parse_args()
    root = args.data
    breeds = {c["id"]: c for c in json.loads((root/"cats.json").read_text())}
    profiles = {i: list(map(float, row)) for i, *row in
                (l.split() for l in Path("Morphology.tsv").read_text().splitlines())}
    if args.blends:
        args.blends.mkdir(parents=True, exist_ok=True)
    for name in args.cats or ["Roux"]+[x for x in breeds if x != "Roux"]:
        started = time.monotonic()
        cat = breeds[name]
        body = cat["body"]
        path = (args.blends/(name+".blend")).resolve() if args.blends else None
        v = np.fromfile(root/(body+".verts"), VERTEX)
        offsets = np.frombuffer(subprocess.check_output([".build/bind", root, body, name]),
                                "<i2").reshape(len(v), 3, 3)
        if args.from_blend:
            if not path:
                cli.error("--from-blend requiert --blends")
            bpy.ops.wm.open_mainfile(filepath=str(path), load_ui=False, use_scripts=False)
            obj = next(o for o in bpy.data.objects if o.get("Praline") == name)
        else:
            p = v["a"][:, :3]+offsets[:, 0].astype("f4")/32767
            p = anatomy(p, profiles[name], cat)
            faces = np.fromfile(root/(body+".indices"), "<u4")
            obj, source = surface(v, faces, p, profiles[name], cat)
            studio(obj, source, v, offsets, cat, root, profiles[name])
            if path:
                bpy.context.preferences.filepaths.save_version = 0
                bpy.ops.wm.save_as_mainfile(filepath=str(path), copy=True, compress=True)
        print(name, *export(obj, cat, root, v, offsets, profiles[name][8]), round(time.monotonic()-started, 2), flush=True)


if __name__ == "__main__":
    main()
