import bpy, bmesh, numpy as np, math, sys, os, time
from mathutils import Vector, Matrix
pi=math.pi
def cl(x,a=0.,b=1.): return np.minimum(np.maximum(x,a),b)
def ss(a,b,x):
    t=cl((x-a)/(b-a)); return t*t*(3-2*t)
def kf(t,ks):
    # smooth (pchip-like) keyframes
    xs=[k[0] for k in ks]; ys=[k[1] for k in ks]
    if t<=xs[0]: return ys[0]
    if t>=xs[-1]: return ys[-1]
    n=len(xs); d=[(ys[i+1]-ys[i])/(xs[i+1]-xs[i]) for i in range(n-1)]
    m=[0]*n
    for i in range(1,n-1): m[i]=0 if d[i-1]*d[i]<=0 else 2*d[i-1]*d[i]/(d[i-1]+d[i])
    i=max(j for j in range(n-1) if xs[j]<=t); h=xs[i+1]-xs[i]; u=(t-xs[i])/h
    return (2*u**3-3*u*u+1)*ys[i]+(u**3-2*u*u+u)*h*m[i]+(-2*u**3+3*u*u)*ys[i+1]+(u**3-u*u)*h*m[i+1]

# ---------- scene
bpy.ops.wm.read_factory_settings(use_empty=True)
sc=bpy.context.scene
sc.render.engine='CYCLES'; sc.cycles.device='CPU'
sc.cycles.use_denoising=True; sc.cycles.denoiser='OPENIMAGEDENOISE'
sc.cycles.max_bounces=6; sc.cycles.diffuse_bounces=3; sc.cycles.glossy_bounces=3; sc.cycles.transmission_bounces=2
sc.cycles.caustics_reflective=False; sc.cycles.caustics_refractive=False
sc.cycles.use_adaptive_sampling=True; sc.cycles.adaptive_threshold=.03
sc.cycles.sample_clamp_indirect=4
sc.render.film_transparent=True; sc.render.use_persistent_data=False; sc.render.use_compositing=False
sc.render.image_settings.file_format='PNG'; sc.render.image_settings.color_mode='RGBA'
sc.view_settings.view_transform='AgX'
try: sc.view_settings.look='AgX - Medium High Contrast'
except Exception as e: print(e)
sc.view_settings.exposure=.15

def mat(name,base,rough=.5,coat=0,sss=0,sssr=(.3,.3,.2),bump=None,var=None,metal=0,spec=.5):
    m=bpy.data.materials.new(name); m.use_nodes=True; nt=m.node_tree; b=nt.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value=(*base,1); b.inputs['Roughness'].default_value=rough
    b.inputs['Metallic'].default_value=metal; b.inputs['Coat Weight'].default_value=coat; b.inputs['Coat Roughness'].default_value=.06
    b.inputs['Specular IOR Level'].default_value=spec
    b.inputs['Subsurface Weight'].default_value=sss; b.inputs['Subsurface Radius'].default_value=sssr; b.inputs['Subsurface Scale'].default_value=.12
    tc=nt.nodes.new('ShaderNodeTexCoord')
    def noise(scale,det=4,kind='ShaderNodeTexNoise'):
        n=nt.nodes.new(kind); n.inputs['Scale'].default_value=scale
        if kind=='ShaderNodeTexNoise': n.inputs['Detail'].default_value=det
        nt.links.new(tc.outputs['Object'],n.inputs['Vector']); return n
    if var:   # (scale, lo, hi, color2)
        n=noise(var[0]); r=nt.nodes.new('ShaderNodeValToRGB'); r.color_ramp.elements[0].position=var[1]; r.color_ramp.elements[1].position=var[2]
        r.color_ramp.elements[0].color=(*var[3],1); r.color_ramp.elements[1].color=(*base,1)
        nt.links.new(n.outputs['Fac'],r.inputs['Fac']); nt.links.new(r.outputs['Color'],b.inputs['Base Color'])
    prev=None
    for kind,scale,strg,dist in (bump or []):
        n=noise(scale,6,'ShaderNodeTexVoronoi' if kind=='v' else 'ShaderNodeTexNoise')
        bp=nt.nodes.new('ShaderNodeBump'); bp.inputs['Strength'].default_value=strg; bp.inputs['Distance'].default_value=dist
        nt.links.new(n.outputs['Distance' if kind=='v' else 'Fac'],bp.inputs['Height'])
        if prev: nt.links.new(prev.outputs['Normal'],bp.inputs['Normal'])
        nt.links.new(bp.outputs['Normal'],b.inputs['Normal']); prev=bp
    return m
MATCHA=(.125,.225,.016)
M_liq=mat('liq',MATCHA,.16,coat=.6,sss=.15,sssr=(.35,.5,.1))
M_cream=mat('cream',(.84,.77,.62),.42,sss=.35,sssr=(.5,.4,.28),bump=[('n',7,.10,.05)])
M_sponge=mat('sponge',(.30,.36,.075),.85,sss=.12,sssr=(.3,.35,.1),var=(9,.35,.62,(.20,.27,.045)),bump=[('v',19,.30,.04),('v',48,.38,.022),('n',60,.3,.02)])
M_cer=mat('ceramic',(.80,.755,.655),.28,coat=.5,var=(26,.30,.36,(.25,.18,.10)),bump=[('n',3,.12,.05)])
M_plate=mat('plate',(.022,.034,.014),.22,coat=.6,var=(30,.33,.38,(.12,.12,.05)),bump=[('n',4,.15,.05)])
M_steel=mat('steel',(.8,.8,.78),.18,metal=1)
M_wood=mat('wood',(.10,.045,.02),.4,coat=.3)
M_pow=mat('pow',(.33,.45,.06),.9)
M_gold=mat('gold',(.72,.52,.20),.8)
def mound_mat():
    m=bpy.data.materials.new('mound'); m.use_nodes=True; nt=m.node_tree
    out=nt.nodes['Material Output']; nt.nodes.remove(nt.nodes['Principled BSDF'])
    def grp(src):
        s=src.node_tree; mp={}
        for n in s.nodes:
            if n.type=='OUTPUT_MATERIAL': continue
            c=nt.nodes.new(n.bl_idname); mp[n]=c
            for i,inp in enumerate(n.inputs):
                try: c.inputs[i].default_value=inp.default_value
                except: pass
        for l in s.links:
            if l.to_node in mp and l.from_node in mp:
                fi=list(l.from_node.outputs).index(l.from_socket); ti=list(l.to_node.inputs).index(l.to_socket)
                nt.links.new(mp[l.from_node].outputs[fi],mp[l.to_node].inputs[ti])
        return next(c for n,c in mp.items() if n.type=='BSDF_PRINCIPLED')
    a=grp(M_cream); b=grp(M_liq); mx=nt.nodes.new('ShaderNodeMixShader'); at=nt.nodes.new('ShaderNodeAttribute'); at.attribute_name='cov'
    mr=nt.nodes.new('ShaderNodeMapRange'); mr.inputs['From Min'].default_value=.0; mr.inputs['From Max'].default_value=.012
    nt.links.new(at.outputs['Fac'],mr.inputs['Value']); nt.links.new(mr.outputs['Result'],mx.inputs[0])
    nt.links.new(a.outputs[0],mx.inputs[1]); nt.links.new(b.outputs[0],mx.inputs[2]); nt.links.new(mx.outputs[0],out.inputs['Surface'])
    return m
M_mound=mound_mat()

def light(loc,tgt,size,power,col):
    l=bpy.data.lights.new('l','AREA'); l.size=size; l.energy=power; l.color=col
    o=bpy.data.objects.new('l',l); sc.collection.objects.link(o); o.location=loc
    o.rotation_euler=(Vector(tgt)-Vector(loc)).to_track_quat('-Z','Y').to_euler(); return o
rig=bpy.data.objects.new('rig',None); sc.collection.objects.link(rig)
for a in [((-5,-5,6),(0,0,0),3,760,(1,.95,.86)),((6,2.5,4),(0,0,0),3,620,(1,.93,.78)),((-5,5,3),(0,0,0),3,380,(.86,1,.8)),((4,-8,1),(0,0,0),5,90,(1,1,1))]:
    light(*a).parent=rig
w=bpy.data.worlds.new('w'); sc.world=w; w.use_nodes=True; w.node_tree.nodes['Background'].inputs[0].default_value=(.80,.86,.74,1); w.node_tree.nodes['Background'].inputs[1].default_value=.24
cam=bpy.data.cameras.new('c'); cam.sensor_width=36; cam.lens=63; camo=bpy.data.objects.new('c',cam); sc.collection.objects.link(camo); sc.camera=camo
PITCH=math.radians(15); DIST=14.
def setcam(cx,cz,dist=DIST,pitch=PITCH):
    camo.location=(cx,-dist*math.cos(pitch),cz+dist*math.sin(pitch)); camo.rotation_euler=(pi/2-pitch,0,0)
    rig.location=(cx,0,cz)

# ---------- mesh helpers
def mesh(name,v,f,mats,smooth=True):
    """f: (n,k) int array or list of arrays"""
    me=bpy.data.meshes.new(name); v=np.asarray(v,np.float32)
    fs=f if isinstance(f,list) else [f]
    loops=np.concatenate([np.asarray(x,np.int32).ravel() for x in fs]); tot=np.concatenate([np.full(len(x),np.asarray(x).shape[1],np.int32) for x in fs])
    me.vertices.add(len(v)); me.vertices.foreach_set('co',v.ravel())
    me.loops.add(len(loops)); me.loops.foreach_set('vertex_index',loops)
    me.polygons.add(len(tot)); st=np.concatenate([[0],np.cumsum(tot)[:-1]]).astype(np.int32)
    me.polygons.foreach_set('loop_start',st)
    me.polygons.foreach_set('use_smooth',np.full(len(tot),smooth))
    me.update(calc_edges=True)
    for m in (mats if isinstance(mats,list) else [mats]): me.materials.append(m)
    return me
def obj(me,parent=None,loc=(0,0,0)):
    o=bpy.data.objects.new(me.name,me); sc.collection.objects.link(o); o.parent=parent; o.location=loc; return o
def gridf(n,m,wrap_n=False,wrap_m=False,off=0):
    i=np.arange(n if wrap_n else n-1); j=np.arange(m if wrap_m else m-1); I,J=np.meshgrid(i,j,indexing='ij'); I=I.ravel();J=J.ravel()
    I2=(I+1)%n; J2=(J+1)%m
    return off+np.stack([I*m+J,I2*m+J,I2*m+J2,I*m+J2],1)
TMP=[]
def tmp(o): TMP.append(o); return o
def clear():
    for o in TMP:
        me=o.data; bpy.data.objects.remove(o); 
        if me and me.users==0: bpy.data.meshes.remove(me)
    TMP.clear()

# ---------- bowl
def smoothprof(p,n):
    p=np.array(p,float); 
    # Catmull-Rom resample
    P=np.vstack([2*p[0]-p[1],p,2*p[-1]-p[-2]]); out=[]
    k=len(p)-1; per=max(2,n//k)
    for i in range(k):
        a,b,c,d=P[i],P[i+1],P[i+2],P[i+3]
        for u in np.linspace(0,1,per,endpoint=False): out.append(.5*((2*b)+(-a+c)*u+(2*a-5*b+4*c-d)*u*u+(-a+3*b-3*c+d)*u**3))
    out.append(p[-1]); return np.array(out)
PV=.82
outer=[(.0,.06),(.40,.06),(.46,0),(.56,.0),(.58,.12),(.80,.22),(1.08,.50),(1.24,.90),(1.30,1.30),(1.335,1.58)]
inner=[(1.285,1.64),(1.225,1.55),(1.19,1.28),(1.13,.90),(.97,.56),(.68,.32),(.30,.22),(.0,.20)]
prof=np.vstack([smoothprof(outer,70),smoothprof(inner,56)])
innp=smoothprof(inner[1:],60)[::-1]  # rising z
def lathe(prof,n,wob=0):
    th=np.arange(n)/n*2*pi; r=prof[:,0][None]; z=prof[:,1][None]
    ww=1+wob*(np.sin(3*th+1)+.6*np.sin(5*th+2.3))[:,None]*cl(z/1.6)
    x=r*ww*np.cos(th)[:,None]; y=r*ww*np.sin(th)[:,None]; zz=np.broadcast_to(z,x.shape)+wob*.8*np.sin(2*th+.5)[:,None]*cl(z/1.6)**4
    return np.stack([x,y,zz],-1).reshape(-1,3),gridf(n,prof.shape[0],wrap_n=True)
v,f=lathe(prof,220,.007); v[:,2]-=PV
bowl=obj(mesh('bowl',v,f,M_cer)); BZ=9.0; BX=-1.95
v,f=lathe(smoothprof([(0,-.10),(1.2,-.10),(1.3,-.16),(1.4,-.16),(1.45,-.09),(2.1,.0),(2.56,.08),(2.59,.11),(2.55,.125),(2.05,.045),(1.8,.0),(1.0,-.005),(0,-.005)],110),260)
plate=obj(mesh('plate',v,f,M_plate))
def Rin(z): return np.interp(z,innp[:,1],innp[:,0],left=0.0)  # inner radius at local z
LIPR,LIPZ=1.285,1.64
def bowl_state(t):
    a=math.radians(kf(t,[(.35,0),(.75,20),(1.2,52),(1.85,72),(2.6,84)])); c,s=math.cos(a),math.sin(a)
    # rotate clockwise seen from camera (toward +x): x'=x c + z s ; z'=-x s + z c
    lx,lz=LIPR,LIPZ-PV
    return a,c,s,lx*c+lz*s,-lx*s+lz*c
def liquid(t):
    a,c,s,Lx,Lz=bowl_state(t)
    lev=min(1.44-PV+.05*math.sin(a), Lz+.035)
    # centre: point on plane inside bowl; horizontal plane z'=lev. local coords: x=x'c - z's, z=x's+z'c
    nphi=200; phi=np.arange(nphi)/nphi*2*pi
    def inside(X,Y):
        lx=X*c-lev*s; lz=X*s+lev*c+PV; r=np.hypot(lx,Y)
        return (r<Rin(np.minimum(lz,1.60)))&(lz>.2)&(lz<1.66)
    xs=np.linspace(-2.2,2.2,900); ok=xs[inside(xs,0*xs)]
    if len(ok)<8: return None
    cx=(ok[0]+ok[-1])/2
    lo=np.zeros(nphi); hi=np.full(nphi,3.)
    # march outward
    rr=np.linspace(0,2.6,700)[None]; X=cx+rr*np.cos(phi)[:,None]; Y=rr*np.sin(phi)[:,None]; I=inside(X,Y); first=np.argmin(I,1); first[I.all(1)]=699
    R=rr[0][np.maximum(first-1,0)]; R=(R+np.roll(R,1)+np.roll(R,-1))/3+.02
    k=60; q=np.linspace(0,1,k)
    X=cx+R[:,None]*q*np.cos(phi)[:,None]; Y=R[:,None]*q*np.sin(phi)[:,None]
    rad=np.hypot(X-cx,Y); an=np.arctan2(Y,X-cx)
    flow=ss(.5,1.2,t)
    Z=lev+.012*np.sin(rad*13+an*2-t*3)*np.exp(-rad*1.2)*(1+flow)+.02*(np.clip(q,.9,1)-.9)[None]*10*.6
    v=np.stack([X,Y,Z],-1).reshape(-1,3); return mesh('liquid',v,gridf(nphi,k,wrap_n=True),M_liq)

# ---------- sweep tube
def tube(P,ra,rb,up,nth,matl,ribs=None,name='tube'):
    P=np.asarray(P,float); n=len(P); T=np.gradient(P,axis=0); T/=np.linalg.norm(T,axis=1)[:,None]+1e-9
    B=np.tile(np.array(up,float),(n,1)); B-=(B*T).sum(1)[:,None]*T; B/=np.linalg.norm(B,axis=1)[:,None]; N=np.cross(B,T)
    th=np.arange(nth)/nth*2*pi; m=1 if ribs is None else ribs(np.arange(n)[:,None]/n,th[None])
    v=P[:,None]+N[:,None]*(ra[:,None]*np.cos(th)*m)[...,None]+B[:,None]*(rb[:,None]*np.sin(th)*m)[...,None]
    return v.reshape(-1,3),gridf(n,nth,wrap_m=True)
FRONT=[(1.02,9.55),(1.3,8.5),(1.6,7.1),(1.85,6.0),(2.4,4.0),(3.0,2.75),(3.35,1.75),(3.62,.9),(3.8,.6)]
TAIL=[(3.9,9.8),(4.12,4.4),(4.4,2.4),(4.6,1.2)]
def stream(t,ztop):
    """matcha ribbon from lip down to front (or mound top)"""
    if t<1.0 or t>4.8: return None
    _,_,_,Lx,Lz=bowl_state(min(t,2.6)); Lx+=BX; Lz+=BZ
    fz=kf(t,FRONT); land=fz<=ztop; bot=max(fz,ztop-.12)
    # path: lead-in inside bowl, over lip, ballistic to x=0
    g=ss(1.0,1.35,t)
    a_,c_,s_,_,_=bowl_state(min(t,2.6)); wd=np.array([-.095*c_-.36*s_,.095*s_-.36*c_])/.372; wn=np.array([-c_,s_])
    W=lambda d,o:[Lx+wd[0]*d+wn[0]*o,0,Lz+wd[1]*d+wn[1]*o]
    lead=np.array([W(.40,.10),W(.22,.17),W(.06,.13),[Lx+.02,0,Lz+.06]])
    X0=0.0; drop=np.linspace(0,1,260)**1.5*(Lz-bot); D=Lz-ztop
    k=(X0-(Lx+.03))
    x=Lx+.03+k*np.minimum(np.sqrt(drop/ max(D,1e-3)),1)*1.0
    x+=.018*np.sin(drop*2.3-t*5)*cl(drop); y=.022*np.sin(drop*1.7+t*4)*cl(drop)
    P=np.vstack([smoothprof(lead,18)[:-1],np.stack([x,y,Lz+.04-drop],1)])
    dd=np.concatenate([np.zeros(len(P)-260),drop]); 
    r=(.105+.10*np.exp(-dd*1.1)+.085*np.exp(-dd*.22))*(.35+.65*g)
    r*=1+.10*np.sin(dd*3.1-t*9)*cl(dd*.6)+.05*np.sin(dd*7.3-t*14)*cl(dd*.6)
    nl=len(P)-260; r[:nl]*=np.linspace(.1,1,nl)**.7
    wide=1+1.5*np.exp(-dd*3.0)
    thin=1-.55*np.exp(-dd*4)
    if t<TAIL[0][0] and not land:   # heavy teardrop at the front
        e=(dd[-1]-dd); B=.10+.17*cl(dd[-1]*.7)
        q=cl(e/(2*B)); r=np.where(e<B,B*np.sqrt(cl(1-(1-e/B)**2)+1e-5),r+(B-r)*(1-ss(B,B*4.2,e)))
    elif land:
        e=(dd[-1]-dd); r=r*(1+1.3*np.exp(-e*7))
    if t>TAIL[0][0]:
        tz=kf(t,TAIL); keep=P[:,2]<tz
        if keep.sum()<6: return None
        P=P[keep]; r=r[keep]; wide=wide[keep]; thin=thin[keep]
        e=P[0,2]-P[:,2]; r=r*np.sqrt(cl(1-(1-cl(e/.5))**2)+1e-5)*1
    r[0]=1e-3 if t<=TAIL[0][0] else r[0]
    rib=lambda s,th:1+.05*np.sin(3*th+s*16-t*3)+.03*np.sin(5*th-s*25+t*4)
    v,f=tube(P,r*thin,r*wide,(0,1,0),48,None,rib); return mesh('stream',v,f,M_liq)

# ---------- cream mound (piped swirl, remeshed once)
def make_mound():
    n=1100; s=np.linspace(0,1,n); turns=3.1
    z=.17+.68*s**1.08; R=.66*(1-s)**.80+.0; a=s*turns*2*pi+.6
    P=np.stack([R*np.cos(a),R*np.sin(a),z],1); r=.30*(1-s)**.55+.012; r*=cl(s/.02)**.5+.02
    P[:,2]+=.13*ss(.93,1,s)
    twist=lambda q,th:1+.13*np.sin(8*th+q*30)
    v,f=tube(P,r,r*.92,(0,0,1),90,None,twist); 
    # solid core + base
    c,fc=lathe(smoothprof([(0,.0),(.80,.0),(.88,.10),(.78,.26),(.5,.5),(.2,.78),(0,.84)],50),90)
    o=obj(mesh('m',np.vstack([v,c]),np.vstack([f,fc+len(v)]),M_mound))
    md=o.modifiers.new('r','REMESH'); md.mode='VOXEL'; md.voxel_size=.0125; md.use_smooth_shade=True
    m2=o.modifiers.new('s','SMOOTH'); m2.factor=.5; m2.iterations=3
    dg=bpy.context.evaluated_depsgraph_get(); me=bpy.data.meshes.new_from_object(o.evaluated_get(dg)); bpy.data.objects.remove(o)
    nv=len(me.vertices); co=np.empty(nv*3,np.float32); me.vertices.foreach_get('co',co); no=np.empty(nv*3,np.float32); me.vertex_normals.foreach_get('vector',no)
    me.polygons.foreach_set('use_smooth',np.ones(len(me.polygons),bool))
    print('mound verts',nv); return me,co.reshape(-1,3).copy(),no.reshape(-1,3).copy()
mound_me,MC,MN=make_mound(); mound_me.materials.clear(); mound_me.materials.append(M_mound)
mound_me.attributes.new('cov','FLOAT','POINT')
rng=np.random.default_rng(7)
MD=[(i*2*pi/11+rng.uniform(-.2,.2),rng.uniform(.0,.42),rng.uniform(.075,.12)) for i in range(11)]
def smax(a,b,k):
    h=cl(.5+.5*(a-b)/k); return b*(1-h)+a*h+k*h*(1-h)
def mound_cov(t):
    """distance inside the poured glaze"""
    g=kf(t,[(3.55,0),(3.75,.16),(4.2,.55),(4.8,.86),(5.6,1)])
    if g<=0: return np.full(len(MC),-1.)
    th=np.arctan2(MC[:,1],MC[:,0]); z=MC[:,2]; r=np.hypot(MC[:,0],MC[:,1]); lim=1.02-.50*g+.05*np.sin(3*th+1)*g
    d=z-lim
    for a,zb,w in MD:
        da=(th-a+pi)%(2*pi)-pi; arc=da*np.maximum(r,.25); low=1.0-(1.0-zb*.9+.04)*g**1.5
        q=np.hypot(arc,np.maximum(low-z,0)); d=smax(d,(w*g**.5-q)*.9,.05)
    return d
def upd_mound(t):
    d=mound_cov(t); off=.034*np.sqrt(np.maximum(1-(1-cl(d/.06))**2,0))
    mound_me.vertices.foreach_set('co',(MC+MN*off[:,None]).astype(np.float32).ravel())
    mound_me.attributes['cov'].data.foreach_set('value',d.astype(np.float32)); mound_me.update()
cake=bpy.data.objects.new('cake',None); sc.collection.objects.link(cake)
mound=obj(mound_me,cake)

# ---------- cake layers
CR=1.5
LAY=[('s',.37),('c',.15),('s',.37),('c',.15),('s',.37),('c',.09)]  # bottom to top
CH=sum(h for _,h in LAY)
def layer(kind,h,seed,a0=0,a1=2*pi):
    full=abs(a1-a0-2*pi)<1e-6; n=int(360*(a1-a0)/(2*pi))+(0 if full else 1); th=a0+(a1-a0)*np.arange(n)/(n if full else n-1)
    rnd=.05 if kind=='s' else h*.45; R=CR if kind=='s' else CR+.012
    pr=[(0,0),(R*.5,0),(R-rnd-.1,0)]+[(R-rnd+rnd*math.sin(q),rnd-rnd*math.cos(q)) for q in np.linspace(0,pi/2,7)]
    pr+=[(R,z) for z in np.linspace(rnd,h-rnd,8)[1:-1]]+[(R-rnd+rnd*math.cos(q),h-rnd+rnd*math.sin(q)) for q in np.linspace(0,pi/2,7)]+[(R-rnd-.1,h),(R*.5,h),(0,h)]
    pr=np.array(pr); r=pr[:,0][None]; z=pr[:,1][None]; T=th[:,None]
    amp=.010 if kind=='s' else .026
    wob=1+amp*(np.sin(7*T+seed)+.7*np.sin(13*T+seed*2+z*6)+.5*np.sin(23*T+seed*3))*(r/R)**8*.8
    x=r*wob*np.cos(T); y=r*wob*np.sin(T); v=np.stack([x,y,np.broadcast_to(z,x.shape)],-1).reshape(-1,3)
    m=len(pr); fs=[gridf(n,m,wrap_n=full)]
    if not full:
        fs.append(np.arange(m)[None,::-1]); fs.append(((n-1)*m+np.arange(m))[None,::1])
    me=mesh('layer_'+kind,v,fs,M_sponge if kind=='s' else M_cream)
    bm=bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm,verts=bm.verts,dist=1e-5); bmesh.ops.recalc_face_normals(bm,faces=bm.faces); bm.to_mesh(me); bm.free()
    if not full:
        
        # sharp rim so shading stays flat on the cut
        me.set_sharp_from_angle(angle=math.radians(50))
    return me
layers=[obj(layer(k,h,i*1.7+1),cake) for i,(k,h) in enumerate(LAY)]
DR=[(i*2*pi/17+rng.uniform(-.12,.12),rng.uniform(.22,1.0),rng.uniform(.06,.105)) for i in range(17)]
def glaze(t,a0=0,a1=2*pi):
    g=kf(t,[(4.75,0),(5.15,.45),(5.6,.8),(6.1,1)])
    if g<=0: return None
    full=abs(a1-a0-2*pi)<1e-6; n=int(900*(a1-a0)/(2*pi))+(0 if full else 1); th=a0+(a1-a0)*np.arange(n)/(n if full else n-1)
    rho=.07; R=CR+.02; u=np.linspace(.9,R+1.25,300); e1=R-rho; e2=e1+rho*pi/2
    q=cl((u-e1)/rho,0,pi/2); r=np.where(u<e1,u,e1+rho*np.sin(q)); z=np.where(u<e2,-rho+rho*np.cos(q),-rho-(u-e2)); nr=np.sin(q); nz=np.cos(q)
    lim=.8+(R+.10-.8)*cl(g/.5)+.035*np.sin(5*th+1)+.025*np.sin(9*th+4)
    T=th[:,None]; U=u[None]; d=np.broadcast_to(lim[:,None]-U,(n,len(u))).copy()
    gd=cl((g-.42)/.58)
    if gd>0:
        for a,l,w in DR:
            da=(T-a+pi)%(2*pi)-pi; low=R-.1+(l*1.0+.12)*gd**(.8+.5*l); q2=np.hypot(da*CR,np.maximum(U-low,0)); ww=w*(.92+.2*np.exp(-((U-low)/.09)**2))
            d=smax(d,ww-q2,.06)
    off=.052*np.sqrt(np.maximum(1-(1-cl(d/.075))**2,0))-.03*(d<=0)
    rr=r[None]+nr[None]*off; zz=z[None]+nz[None]*off
    v=np.stack([rr*np.cos(T),rr*np.sin(T),zz],-1).reshape(-1,3); f=gridf(n,len(u),wrap_n=full)
    keep=(d.ravel()[f]>-.03).any(1); f=f[keep]
    fs=[f]
    if not full:   # close the cut edges
        base=len(v); vi=np.stack([(r-.002*nr)[None]*np.cos(th[[0,-1]])[:,None],(r-.002*nr)[None]*np.sin(th[[0,-1]])[:,None],np.broadcast_to((z-.002*nz)[None],(2,len(u)))],-1).reshape(-1,3); v=np.vstack([v,vi]); m=len(u)
        for side,row in ((0,0),(1,n-1)):
            j=np.where(d[row,:-1]>0)[0]; fs.append(np.stack([row*m+j,row*m+j+1,base+side*m+j+1,base+side*m+j],1))
    return mesh('glaze',v,fs,M_liq)

def place_cake(t):
    """growing cake; returns height under the mound"""
    win={5:(3.85,4.45),4:(3.95,4.65),3:(4.3,4.95),2:(4.4,5.15),1:(4.75,5.35),0:(4.85,5.6)}
    z=0
    for i,(o,(k,h)) in enumerate(zip(layers,LAY)):
        a,b=win[i]; q=ss(a,b,t); o.hide_render=q<=.002
        s=.45+.55*(1-(1-cl((t-a)/(b-a)))**3); o.scale=(s*(1+.05*math.sin(q*pi)),)*2+(max(q,1e-3),); o.location=(0,0,z); z+=h*q
    mound.location=(0,0,z-.02); return z

# ---------- clip 1
def clip1(t):
    clear()
    cx=kf(t,[(.35,BX+.87),(1.6,0)]); cz=kf(t,[(.4,BZ-.06),(1.55,BZ),(2.0,8.2),(2.4,6.3),(3.0,3.0),(3.6,1.35),(4.2,1.12),(6.1,1.16)])
    setcam(cx,cz,kf(t,[(.3,11.6),(1.8,14),(3.2,14),(4.2,12.6),(5.6,13.2)]),math.radians(kf(t,[(.3,24),(1.6,15)])))
    a,c,s,Lx,Lz=bowl_state(t); bowl.rotation_euler=(0,a,0); bowl.location=(BX,0,BZ)
    vis=t<3.0; bowl.hide_render=not vis; low=t>2.0
    if vis:
        l=liquid(t)
        if l: tmp(obj(l,loc=(BX,0,BZ)))
    plate.hide_render=mound.hide_render=not low
    for o in layers: o.hide_render=True
    H=0
    if low:
        H=place_cake(t); upd_mound(t)
        g=glaze(t)
        if g: tmp(obj(g,cake,(0,0,H)))
    cake.rotation_euler=(0,0,.35*ss(3.6,6.16,t)-.35)
    st=stream(t,H+.90)
    if st: tmp(obj(st))

# ---------- clip 2
WA=math.radians(-80); WH=math.radians(23)   # wedge direction in cake space (toward camera is -90deg)
C2={}
def setup2():
    clear(); place_cake(7); upd_mound(7); bowl.hide_render=True; plate.hide_render=False
    wedge=bpy.data.objects.new('wedge',None); sc.collection.objects.link(wedge); wedge.parent=cake
    whole=[*layers,mound,obj(glaze(7),cake,(0,0,CH))]; main=[];wed=[]
    z=0
    for i,(k,h) in enumerate(LAY):
        main.append(obj(layer(k,h,i*1.7+1,WA+WH,WA-WH+2*pi),cake,(0,0,z))); wed.append(obj(layer(k,h,i*1.7+1,WA-WH,WA+WH),wedge,(0,0,z))); z+=h
    main.append(obj(glaze(7,WA+WH,WA-WH+2*pi),cake,(0,0,CH))); wed.append(obj(glaze(7,WA-WH,WA+WH),wedge,(0,0,CH)))
    def bis(planes):
        bm=bmesh.new(); bm.from_mesh(mound_me)
        for n in planes:   # keep the side the normal points to
            r=bmesh.ops.bisect_plane(bm,geom=bm.verts[:]+bm.edges[:]+bm.faces[:],plane_co=(0,0,0),plane_no=n,clear_inner=True)
            ed=[e for e in bm.edges if e.is_boundary]; nf=bmesh.ops.triangle_fill(bm,use_beauty=True,edges=ed)['geom']
            for f in nf:
                if isinstance(f,bmesh.types.BMFace):
                    f.material_index=1; f.smooth=False
                    if f.normal.dot(Vector(n))>0: f.normal_flip()
        me=bpy.data.meshes.new('mpart'); bm.to_mesh(me); bm.free(); me.materials.append(M_mound) if not len(me.materials) else None; me.materials.append(M_cream); me.set_sharp_from_angle(angle=math.radians(60)); return me
    A,B=WA-WH,WA+WH; nA=(-math.sin(A),math.cos(A),0); nB=(math.sin(B),-math.cos(B),0); neg=lambda n:tuple(-q for q in n)
    wed.append(obj(bis([nA,nB]),wedge,mound.location)); main.append(obj(bis([neg(nA)]),cake,mound.location)); main.append(obj(bis([nA,neg(nB)]),cake,mound.location))
    # knife: blade in local xz plane, tip toward -x (axis), handle +x
    bl=np.array([(-.12,.0),(.2,-.0),(1.9,.0),(1.9,.42),(.35,.42),(-.02,.2)]); nb=len(bl); th=.012
    v=[];  
    for y in(-1,1):
        for x,zz in bl: v.append((x,y*(th if zz>.1 else .001),zz))
    bme=bpy.data.meshes.new('blade'); bme.from_pydata(v,[],[tuple(range(nb))[::1],tuple(range(nb,2*nb))[::-1]]+[(i,(i+1)%nb,nb+(i+1)%nb,nb+i) for i in range(nb)]); bme.materials.append(M_steel)
    knife=bpy.data.objects.new('knife',None); sc.collection.objects.link(knife); knife.parent=cake
    kb=obj(bme,knife)
    P=np.stack([np.linspace(1.88,3.05,40),0*np.arange(40),np.linspace(.26,.22,40)],1); e=np.linspace(0,1,40); r=.115*np.sqrt(np.clip(1-(np.abs(e*2-1))**10,1e-4,1))*(1+.08*np.cos(e*7)); hv,hf=tube(P,r*.55,r,(0,0,1),28,None); 
    kh=obj(mesh('handle',hv,hf,M_wood),knife)
    C2.update(whole=whole,main=main,wed=wed,wedge=wedge,knife=knife,kn=[kb,kh])
    # particles
    r=np.random.default_rng(3); N=2600; N1=900
    t0=np.empty(N); pos=np.empty((N,3)); vel=np.empty((N,3))
    def edge(n,a): q=r.uniform(.15,1.5,n); return np.stack([q*np.cos(a),q*np.sin(a),r.uniform(.6,1.0,n)*CH],1)
    h=N1//2
    t0[:h]=r.uniform(1.0,1.35,h); pos[:h]=edge(h,WA+WH); t0[h:N1]=r.uniform(1.6,1.95,N1-h); pos[h:N1]=edge(N1-h,WA-WH)
    t0[N1:]=2.12+r.exponential(.10,N-N1); pos[N1:]=np.where(r.random((N-N1,1))<.5,edge(N-N1,WA+WH),edge(N-N1,WA-WH))
    ang=r.uniform(0,2*pi,N); out=r.gamma(2.2,.55,N); vel[:,0]=np.cos(ang)*out; vel[:,1]=np.sin(ang)*out*.8; vel[:,2]=r.gamma(3.0,.95,N)
    vel[:N1]*=.5; sz=r.gamma(1.6,.0085,N)+.005; big=r.random(N)<.05; sz[big]*=2.4
    C2.update(t0=t0,pos=pos,vel=vel,sz=np.minimum(sz,.07),gold=r.random(N)<.42)
    bm=bmesh.new(); bmesh.ops.create_icosphere(bm,subdivisions=1,radius=1); bm.verts.ensure_lookup_table()
    C2['iv']=np.array([x.co[:] for x in bm.verts]); C2['if']=np.array([[x.index for x in f.verts] for f in bm.faces]); bm.free(); C2['j']=r.uniform(.7,1.3,(N,len(C2['iv']),1))
def particles(t):
    d=t-C2['t0']; on=d>0
    if not on.any(): return
    k=1.5; dd=np.maximum(d,0)[:,None]; e=(1-np.exp(-k*dd))/k
    p=C2['pos']+C2['vel']*e; p[:,2]-=(1.15*(dd-e)/k*1.6)[:,0]
    life=cl(1-(d-1.5)/1.4)*cl(d/.05); s=C2['sz']*life; on&=(s>.002)&(p[:,2]>.08)
    for flag,m in((False,M_pow),(True,M_gold)):
        q=on&(C2['gold']==flag); n=q.sum()
        if n==0: continue
        v=p[q][:,None]+C2['iv'][None]*s[q][:,None,None]*C2['j'][q]; nv=len(C2['iv'])
        f=(C2['if'][None]+np.arange(n)[:,None,None]*nv).reshape(-1,3); tmp(obj(mesh('pow',v.reshape(-1,3),f,m),cake))
def clip2(t):
    clear()
    cz=kf(t,[(0,1.16),(.9,1.10),(2.4,1.02),(3.6,1.13),(4.2,1.15)]); cx=kf(t,[(0,0),(2.3,0),(3.7,-1.25),(4.2,-1.35)]); setcam(cx,cz,kf(t,[(0,13.2),(2.2,14),(4.2,15)]),math.radians(kf(t,[(0,15),(2.2,18),(4.2,17)])))
    cake.rotation_euler=(0,0,kf(t,[(0,0),(.9,.10),(2.6,.02),(4.2,-.16)]))
    cut=t>=1.05
    for o in C2['whole']: o.hide_render=cut
    for o in C2['main']+C2['wed']: o.hide_render=not cut
    s=kf(t,[(2.08,0),(2.6,.55),(3.0,.95)]); q=ss(2.5,3.9,t); rot=math.radians(50)*q
    dx,dy=math.cos(WA),math.sin(WA); c0=np.array([dx,dy]); ce=c0*(1+s)*(1-q)+np.array([1.20,-1.46])*q
    cr,sr=math.cos(rot),math.sin(rot); C2['wedge'].rotation_euler=(0,0,rot); C2['wedge'].location=(ce[0]-(cr*c0[0]-sr*c0[1]),ce[1]-(sr*c0[0]+cr*c0[1]),.05*math.sin(pi*cl((t-2.08)/1.8)))
    top=CH+1.9; k=C2['knife']
    z=kf(t,[(.45,top+2.2),(.8,CH+1.05),(1.35,.06),(1.42,.06),(1.62,CH+1.15),(1.72,CH+1.0),(2.02,.06),(2.08,.06),(2.5,top+2.4)])
    a=WA+WH+(-2*WH)*ss(1.45,1.7,t)
    k.location=(0,0,z); k.rotation_euler=(0,math.radians(kf(t,[(.45,-16),(1.35,0),(1.45,0),(1.65,-10),(2.02,0),(2.1,0),(2.5,-16)])),a)
    for o in C2['kn']: o.hide_render=t<.42 or t>2.52
    particles(t)
def render(path,w,spp):
    sc.render.resolution_x=w; sc.render.resolution_y=w*9//16; sc.cycles.samples=spp; sc.render.filepath=path; bpy.ops.render.render(write_still=True)

def sprig():
    clear()
    for o in [bowl,plate,mound,*layers]: o.hide_render=True
    M=mat('leaf',(.075,.19,.018),.3,coat=.35,sss=.2,sssr=(.2,.5,.05),var=(2.2,.35,.65,(.045,.125,.012)))
    M2=mat('bud',(.30,.42,.07),.35,coat=.3,sss=.2)
    def leaf(L,W,bend,rot,mt,fold=.3):
        n,m=260,81; u=np.linspace(0,1,n)[:,None]; q=np.linspace(-1,1,m)[None]
        w=W*2.05*u**.62*(1-u)**.85*(1+.022*(1-np.abs((u*34)%1*2-1))*(np.abs(q)>.9))+.012
        vein=np.abs(((u*9-np.abs(q)*1.6)%1)-.5)*2
        x=q*w; z=fold*np.abs(x)**1.25*(1-.3*u)-.028*(vein**7)*(np.abs(q)>.05)*(1-np.abs(q))**.4+.05*np.sin(u*13+q*2)*np.abs(q)**2-.03*np.exp(-(x/.022)**2)
        a=bend*u; y=L*u
        Y=np.where(bend==0,y,np.sin(a)*L/bend); Z=(1-np.cos(a))*L/bend
        v=np.stack([x,Y-z*np.sin(a),-Z+z*np.cos(a)],-1).reshape(-1,3); o=obj(mesh('leaf',v,gridf(n,m),mt)); sm=o.modifiers.new('s','SOLIDIFY'); sm.thickness=.012; o.rotation_euler=rot; TMP.append(o); return o
    leaf(2.7,.62,.55,(math.radians(62),math.radians(-48),math.radians(6)),M); leaf(2.45,.60,.65,(math.radians(58),math.radians(50),math.radians(-12)),M)
    leaf(1.7,.20,.25,(math.radians(84),math.radians(4),0),M2,1.6)
    P=np.array([[0.02*math.sin(3*q),0,.1-1.2*q] for q in np.linspace(0,1,40)]); r=np.linspace(.055,.075,40); v,f=tube(P,r,r,(0,1,0),24,M2); tmp(obj(mesh('stem',v,f,M2)))
    setcam(0,.55,10.5,math.radians(10))
sc.cycles.denoising_prefilter='FAST'; sc.cycles.denoising_quality='BALANCED'; sc.cycles.max_bounces=4; sc.cycles.diffuse_bounces=2; sc.cycles.glossy_bounces=2
