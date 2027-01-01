"""Rig Grab3D's static domestic tabby in the bind coordinates of the shared motion clips."""
import json
import struct
from pathlib import Path
import numpy as np

work = Path("work")
with (work / "domestic.glb").open("rb") as model:
    scene = json.loads(model.read(struct.unpack("5I", model.read(20))[3]))
    model.read(8)
    binary = model.read()

def block(index):
    buf = scene["bufferViews"][index]
    return binary[buf["byteOffset"]:buf["byteOffset"]+buf["byteLength"]]

def ramp(a,b,t):
    p = np.clip((t-a)/(b-a),0,1)
    return p*p*(3-2*p)

verts = np.frombuffer(block(3),"f4").reshape(-1,8)
rotation = np.array([[.80,0,-.60],[0,1,0],[.60,0,.80]])
x,y,z = (verts[:,:3] @ rotation).T
normals = verts[:,3:6] @ rotation
centre = -.032 - .014*ramp(-.08,.07,z)
p = np.stack([(x-centre)*1.48,y*1.50,z*1.55+.18],axis=1)
# The head on this model is naturally turned to one side.
p[:,0] -= .048*ramp(.28,.37,y)*ramp(0,.1,z)
p[:,2] -= .024*ramp(.26,.4,y)
p[:,1] += .041*ramp(.07,.135,y) * (1-ramp(.135,.29,y))
p[:,0] *= .92
p[:,2] += .038*ramp(-.09,.075,z)
# Uncurl the raised tail along its central axis and bind it to the four mobile tail joints.
k = np.array([.245,.275,.305,.325,.355,.395,.425,.455,.48,.50])
cx = np.interp(y,k,[-.021,-.015,-.010,-.004,.005,.017,.021,.014,-.001,-.004])
cz = np.interp(y,k,[-.163,-.181,-.198,-.209,-.224,-.239,-.241,-.235,-.219,-.21])
w = ramp(.246,.328,y)*ramp(-.117,-.181,z)
t = np.clip((y-.245)/.255,0,1)
u = (z-cz)*1.26
axis = np.stack([.01+(x-cx)*1.22, .375+t*.243+u*.79, -.09-.385*t+u*.61],axis=1)
p += w[:,None]*(axis-p)
# Sample continuous influences along the spine and four articulated legs.
weights = np.zeros((len(p),55),dtype='f4')
def chain(indices,keys,d,amount):
    for i,idx in enumerate(indices):
        a = 1 if i == 0 else ramp(keys[i-1],keys[i],d)
        b = 1 if i+1 == len(keys) else 1-ramp(keys[i],keys[i+1],d)
        weights[:,idx] += a*b*amount

chain([50,51,52,53],[.08,.32,.6,.86],t,w)
rear = ramp(-.034,-.088,z) * (1-ramp(.126,.265,y))
front = ramp(.012,.066,z) * (1-ramp(.115,.248,y))
side = ramp(-.018,.018,x-centre)
for f,hip,shoulder in [(side,2,17),(1-side,7,23)]:
    chain([hip+3,hip+2,hip+1,hip],[.012,.052,.095,.15],y,rear*f*(1-w))
    chain([shoulder+3,shoulder+2,shoulder+1,shoulder],[.01,.058,.11,.163],y,front*f*(1-w))
chain([1,12,13,15],[.022,.127,.225,.33],p[:,2],(1-w)*(1-rear-front))
ix = np.argsort(-weights,axis=1)[:,:4]
weights = np.take_along_axis(weights,ix,axis=1)
weights /= weights.sum(axis=1,keepdims=True)
from Sculpt import sculpt
(work / 'domestic.jpg').write_bytes(block(1))
p,normals = sculpt(p,normals,block(4),verts[:,6:],work / 'domestic.jpg')
out = np.empty(len(p),dtype=[('vert','f4',8),('ids','u1',4),('weights','f4',4)])
out['vert'] = np.hstack([p,normals,verts[:,6:]])
out['ids'] = ix
out['weights'] = weights
assert out.itemsize == 52 and np.isfinite(weights).all()
out.tofile(work / 'domestic.verts')
(work / 'domestic.indices').write_bytes(block(4))

# Vertex clustering for live previews. Preserve UV seams and the denser face mesh.
def live(prefix, vertex, index):
    buf = np.frombuffer(vertex,dtype=out.dtype)
    tris = np.frombuffer(index,dtype="u4").reshape(-1,3)
    xyz = buf["vert"][:,:3]
    face = (xyz[:,1]>.415)&(xyz[:,2]>.258)
    point = np.rint(xyz/np.where(face[:,None],.0025,.0044)).astype("i8")
    uv = (buf["vert"][:,6:]*20).astype("i8")
    key = ((point[:,0]*2048 + point[:,1])*2048 + point[:,2])*2048 + uv[:,0]*32 + uv[:,1]
    _,first,remap = np.unique(key,return_index=True,return_inverse=True)
    t = remap[tris]
    t = t[(t[:,0]!=t[:,1])&(t[:,1]!=t[:,2])&(t[:,0]!=t[:,2])]
    buf[first].tofile(work/(prefix+".compact.verts"))
    t.astype("u4").tofile(work/(prefix+".compact.indices"))
    print(prefix,len(first),"points",len(t),"triangles")
live("domestic",out,block(4))
with (work / "cat.glb").open("rb") as model:
    scene = json.loads(model.read(struct.unpack("5I",model.read(20))[3]))
    model.read(8)
    binary = model.read()
live("maine",block(3),block(4))
