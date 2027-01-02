#include <metal_stdlib>
using namespace metal;
struct Vertex { packed_float3 p, n; packed_float2 uv; uchar4 j; packed_float4 w; };
struct Out { float4 pos [[position]]; float3 n; float2 uv; float3 eye; float shorthair; float fibre; float3 flow; float3 rest; };
vertex Out skinMesh(uint i [[vertex_id]], const device Vertex* mesh [[buffer(0)]],
                    constant float4x4* bones [[buffer(1)]], constant float4& cam [[buffer(2)]], constant int& fuzz [[buffer(3)]], constant float& floorY [[buffer(4)]], constant float4& expression [[buffer(5)]], constant float4* style [[buffer(6)]], const device packed_short3* shape [[buffer(7)]], constant float4* dq [[buffer(8)]]) {
    uint endpoint = i%3; if(fuzz==2) { uint c=i%6; endpoint=c==0||c==3?0:c==1?1:c==5?2:3; }
    if(fuzz==1) i/=3; if(fuzz>=5) i=(i/3)*uint(fuzz-3); if(fuzz==2) i/=6;
    Vertex v = mesh[i];

    float build = sign(style[1].w);
    float mass = build == 0. ? 0. : clamp(2.*(abs(style[1].w)-1.),-1.,1.);
    float3 neutral = float3(shape[3*i]);
    float3 change = float3(shape[3*i+(mass<0.?1:2)]);
    float3 bind = float3(v.p) + (neutral+abs(mass)*change)/32767.;
    float mask = cam.z<0 ? smoothstep(.338,.495,v.p.y)*smoothstep(.202,.351,v.p.z) : smoothstep(.329,.467,v.p.y)*smoothstep(.212,.33,v.p.z);
    float trunk = smoothstep(-.214,-.075,v.p.z)*(1.-mask)*smoothstep(.16,.296,v.p.y);
    bind.x *= 1.+build*(.081*trunk+.05*mask);
    bind.y += build*trunk*(v.p.y-.342)*.075;
    bind.z += build*.006*trunk*smoothstep(.17,.375,v.p.z);
    float4 body = style[2];
    float time = body.y;
    float inhale = sin(2.07*time+.41*sin(.53*time));
    float ribs = smoothstep(.125,.263,bind.y)*smoothstep(-.075,.114,bind.z)*(1.-smoothstep(.21,.368,bind.z));
    bind.x *= 1.+.037*ribs*inhale;
    bind.y += .0038*ribs*inhale;
    int coat = int(style[0].w);
    if (mask>0.) {

    float ear = (cam.z<0 ? smoothstep(.593,.68,bind.y) : smoothstep(.562,.648,bind.y))*mask;
    float listen = smoothstep(.989,1.,sin(time*1.17+.84*sin(time*.73)+sign(bind.x)*1.63));
    float swivel = (listen*.019 + expression.w*.012*(.5+.5*sin(time*6.4+sign(bind.x)*1.5)))*(1.-expression.x);
    bind.z -= ear*swivel;
    bind.x += ear*sign(bind.x)*.46*swivel;
    bind.x += ear*sign(bind.x)*.009*listen;
    bind.z -= ear*expression.x*.052;
    bind.y -= ear*expression.x*.046;
    bind.x += ear*sign(bind.x)*expression.x*.028;
    float3 local = float3(v.p) - (cam.z<0?float3(.002,.557,.524):float3(.018,.534,.458));
    float3 lids = (float3(abs(local.x),local.yz)-float3(.035,0,.001))*float3(51.,76.,30.);
    bind.y -= .006*expression.z*tanh(135.*local.y)*exp(-dot(lids,lids));
    float jaw = smoothstep(.044,.075,-local.y)*(1.-smoothstep(.09,.13,-local.y))*smoothstep(-.052,.009,local.z);
    bind.y -= style[3].z*.021*jaw;
    bind.z -= style[3].z*.006*jaw;
    bind.x += sign(local.x)*.003*expression.z*jaw;
    }
    if (coat==9) bind += float3(v.n)*.004*cos(285.*bind.z+74.*bind.y);
    if(expression.y>0.) {
    float scruff = exp(-dot((bind-float3(0,.466,.319))*float3(15,18,16),(bind-float3(0,.466,.319))*float3(15,18,16)));
    bind.y += expression.y*.042*scruff;
    bind.z += expression.y*.019*scruff;
    }
    // Blend rigid motions before transforming positions. Align quaternion
    // signs with the strongest influence to take the short arc across a joint.
    uint first = 2u*v.j.x;
    float4 refQ = dq[first];
    float4 realQ = refQ*v.w.x;
    float4 dualQ = dq[first+1u]*v.w.x;
    for(uint k=1u;k<4u;k++) {
        if(v.w[k]>0.) {
            uint at = 2u*v.j[k];
            float w = dot(refQ,dq[at])<0. ? -v.w[k] : v.w[k];
            realQ += w*dq[at];
            dualQ += w*dq[at+1u];
        }
    }
    // Transfer the coat in oblique rings around the cervical axis.
    // A height mask alone pulls the nape into the skull and leaves the
    // underside on the chest whenever the animal stretches forward.
    float joint = mask;
    if(cam.z<0.) {
        float along = dot(bind.yz-float2(.37,.32),float2(.74,.67));
        float collar = smoothstep(-.035,.187,along) * smoothstep(.142,.266,bind.z)
                       * smoothstep(.254,.35,bind.y);
        joint = mix(mask,collar,.86);
    }
    if(joint>0.) {
        // Smooth the crease where the two linear weight ramps used to
        // meet. The three influences stay normalized through a head turn.
        float span=2.*joint-1.;
        float shoulder=max(0.,.48-abs(span));
        float share=abs(span)+shoulder*shoulder/1.92;
        float neckWeight=1.-share;
        float chestWeight=(share-span)*.5*(dot(realQ,dq[112])<0.?-1.:1.);
        float skullWeight=(share+span)*.5*(dot(dq[110],dq[112])<0.?-1.:1.);
        realQ=realQ*chestWeight+neckWeight*dq[112]+skullWeight*dq[110];
        dualQ=dualQ*chestWeight+neckWeight*dq[113]+skullWeight*dq[111];
    }
    float invLen = rsqrt(max(.00001,dot(realQ,realQ)));
    realQ *= invLen;
    dualQ *= invLen;
    float3 q = realQ.xyz;
    float3 translation=2.*(realQ.w*dualQ.xyz-dualQ.w*q+cross(q,dualQ.xyz));
    // Keep a common anatomical coordinate for the surface and its fibres.
    float3 restCoat = bind;
    float fibre = 0.;
    float3 restN = float3(v.n);
    float3 lay = mix(float3(0,-.55,-.84),float3(0,-1.,-.12),1.-smoothstep(.20,.34,bind.y));
    lay = mix(lay,float3(.03,.38,-.90),smoothstep(.16,.27,-bind.z));
    lay = mix(lay,float3(0,-.77,-.41),mask);
    float3 tangent = normalize(lay-restN*dot(restN,lay)+restN*.065);
    float3 groom = normalize(tangent + restN*.39);
    if (fuzz==1 || fuzz>=5) {
        uint h = i*747796405u+2891336453u;
        h = ((h>>((h>>28u)+4u))^h)*277803737u;
        float3 random = float3(h&255u,(h>>8)&255u,(h>>16)&255u)/255.;
        // A common direction for each small lock, short guard hairs at the edges.
        float lock = sin(111.*bind.y+52.*bind.z+7.*sin(25.*bind.x)+4.*sin(38.*bind.z));
        groom = normalize(groom + float3(.047*lock,.08*lock,.025*lock));
        float3 n = float3(v.n);
        float wave = sin(81.*bind.z+57.*bind.y+9.*sin(bind.y*18.));
        float3 flow = normalize(groom+(random-.5)*.24+float3(.15*wave,.09*wave,0.));
        float len = style[3].y*(cam.z<0?.012:.040)*(.41+.74*random.x);
        len *= (.27+.73*smoothstep(.04,.2,bind.y))*(1.-.93*mask);
        if(coat==10) {
        bind.x*=.95;
        bind.z-=.015*smoothstep(.22,.43,bind.z)*(1.-mask);
    }
    if(coat==9) len *= .8+.35*wave;
        if(coat==10) len *= .015;
        if(coat==15) len *= .32;
        fibre = (random.z-.5)*.095 + .014*wave + .013*lock;
        if(endpoint==2) {
            bind += flow*len;
            fibre += .07;
        } else {
            bind += normalize(cross(flow,n)+float3(.01))*(endpoint==1?.0019:-.0019)*(fuzz>=5?1.32:1.);
            bind += n*.001;
        }
    }
    float3 p = bind + 2.*cross(q,cross(q,bind)+realQ.w*bind)+translation;
    // Glide the muscular outline of each shoulder with its own humerus.
    // Fade at the midline, elbow and poll so neither blade drags the ribs
    // or the other leg. Both reference points move with the torso.
    if(v.p.y>.246 && v.p.y<.51 && v.p.z>.14 && v.p.z<.45) {
        float side = sign(v.p.x);
        float3 glenoid = (bones[side<0.?23:17]*float4(side*.068,.34,.342,1)).xyz;
        float3 chest = (bones[15]*float4(side*.068,.34,.342,1)).xyz;
        float3 glide = clamp(glenoid-chest,-.078,.078);
        float blade = smoothstep(.14,.26,v.p.z)*(1.-smoothstep(.341,.45,v.p.z));
        blade *= smoothstep(.246,.338,v.p.y)*(1.-smoothstep(.429,.51,v.p.y));
        blade *= smoothstep(.009,.076,abs(v.p.x))*(1.-mask);
        float3 thorax = (bones[15]*float4(bind,1)).xyz;
        p = mix(p,thorax,.27*blade);
        p.z += blade*glide.z*.30;
        p.y += blade*(.18*glide.y-.13*glide.z+.002);
        p.x += side*blade*(.003+.07*abs(glide.z));
    }
    // The withers and the occiput do not rotate about the same pivot.
    // Carry the dorsal skin on a spline between them. Measure its depth
    // below the rest contour, keeping the guard hairs off the skin.
    bool shorthair = cam.z<0.;
    float begin = shorthair ? .161 : .149;
    float end = shorthair ? .392 : .328;
    if(restCoat.y>.33 && restCoat.z>begin && restCoat.z<end) {
        float3 withers = (bones[13]*float4(0,shorthair?.485:.454,begin,1)).xyz;
        float3 skull = (bones[55]*float4(0,shorthair?.623:.597,end,1)).xyz;
        float t = (restCoat.z-begin)/(end-begin);
        float ridge = shorthair
            ? .48+.055*smoothstep(.22,.74,t)+.089*smoothstep(.70,1.04,t)
            : .452+.034*smoothstep(.17,.53,t)+.11*smoothstep(.50,.97,t);
        float weight = smoothstep(-.105,-.017,restCoat.y-ridge);
        weight *= 1.-smoothstep(.028,.102,abs(restCoat.x));
        weight *= smoothstep(0.,.33,t)*(1.-smoothstep(.78,1.,t));
        weight *= smoothstep(.032,.15,skull.z-withers.z);
        float3 strand = bind-restCoat;
        float3 root = p-strand-2.*cross(q,cross(q,strand)+realQ.w*strand);
        float u = saturate((root.z-withers.z)/max(.032,skull.z-withers.z));
        float h = mix(withers.y,skull.y,u*u*(1.76-.76*u));
        float relief = h-root.y+min(.004,restCoat.y-ridge);
        p.y += weight*clamp(relief,-.051,.045);
    }
    // A swept, tapered tail keeps the radius through deep bends between joints.
    float tail = dot(float4(v.j>=uchar4(50)),float4(v.w));
    if(cam.z<0 && tail>.01) {
        float t = saturate(dot(bind.yz-float2(.375,-.09),float2(.243,-.385))/.2073);
        float r = 1.-t;
        float3 a = (bones[1]*float4(0,.387,-.119,1)).xyz;
        float3 b = (bones[50]*float4(0,.396,-.242,1)).xyz;
        float3 c = (bones[51]*float4(0,.457,-.315,1)).xyz;
        float3 d = (bones[52]*float4(0,.54,-.411,1)).xyz;
        float3 e = (bones[53]*float4(0,.618,-.485,1)).xyz;
        float3 centre = r*r*r*r*a+4.*r*r*r*t*b+6.*r*r*t*t*c+4.*r*t*t*t*d+t*t*t*t*e;
        float3 tangent = normalize(r*r*r*(b-a)+3.*r*r*t*(c-b)+3.*r*t*t*(d-c)+t*t*t*(e-d));
        float3 across = normalize(cross(tangent,float3(1.,0.,0.)));
        float radial = dot(bind.yz-float2(.375,-.09),float2(.846,.533));
        float3 ring = (bind.x-.010)*normalize(cross(across,tangent))-radial*across;
        centre += .074*t*t*t*t*tangent;
        // Keep the cross-section round between the root and the tapered tip.
        float radius = length(ring);
        float bodyRadius = (.047-.009*t);
        ring *= mix(1.,clamp(bodyRadius/max(.001,radius),.68,1.32),.62*smoothstep(.04,.22,t)*(1.-smoothstep(.85,1.,t)));
        centre += tangent*max(0.,dot(bind.yz-float2(.618,-.475),float2(.533,-.846)));
        float3 root = (bones[1]*float4(bind,1)).xyz;
        p = mix(root,centre+ring*(.91-.22*t),tail);
    }
    if(tail>.01 && style[3].x != 1.) {
        float3 base = (bones[1]*float4(0,.35,-.127,1)).xyz;
        p = mix(p,base,(1.-style[3].x)*tail);
    }
    if(abs(cam.z)<.80 && bind.z<.05 && bind.y<.245) {
        p.z += (1.-smoothstep(.05,.255,bind.y))*.055;
    }
    float3 n = restN + 2.*cross(q,cross(q,restN)+realQ.w*restN);
    float3 combed = groom + 2.*cross(q,cross(q,groom)+realQ.w*groom);
    float3 eye = float3(-cos(cam.x),0,sin(cam.x));
    float3 right = float3(sin(cam.x),0,cos(cam.x));
    float3 up = float3(0,1,0)*cos(cam.y) - eye*sin(cam.y);
    eye = eye*cos(cam.y) + float3(0,1,0)*sin(cam.y);
    float y = dot(p,up);
    // Compress the fur at the floor rather than suspending the body from a stray toe or hair.
    float contact = y-floorY;
    if (contact<.060) {
        float c = saturate((contact+.028)/.088);
        y = floorY + c*c*(.092-.032*c);
    }
    if (fuzz==2) {
        uint strand = i / 12;
        float signSide = strand<6 ? -1. : 1.;
        float row = float(strand%6);
        float u = (float(i%12)+(endpoint>=2?1.:0.))/12.;
        float outwards = signSide*(.012+(.108-.014*cos(4.4*row))*u);
        float3 root = cam.z<0 ? float3(.003,.511,.558) : float3(.018,.493,.494);
        float3 across = float3(1.,0.,0.);
        float3 muzzle = float3(0.,0.,1.);
        float3 whisk = root+outwards*across+(-.002+.021*sin(2.5*u)+row*.0014)*muzzle;
        whisk.z -= body.z + u*u*(.035*expression.x-.013*expression.w);
        whisk.y += (body.w-1.)*.21;
        whisk.y += (.003+.011*u)*(row-2.5)-u*u*(.018+.009*sin(2.4*row));
        p = (bones[55]*float4(whisk,1)).xyz;
        y = dot(p,up)+(endpoint%2==0?-1.:1.)*.00097*(1.-.84*u);
        y = max(y,floorY);
        fibre = 5.+u;
    }
    if(fuzz==4) {
        uint segment=i/6;
        uint k=i%6;
        float u=(float(segment)+(k==2||k==4||k==5?1.:0.))/8.;
        float side=(k==1||k==2||k==4?1.:-1.);
        float3 base = cam.z<0?float3(.002,.501,.551):float3(.018,.478,.489);
        base.z-=body.z;
        base.y+=(body.w-1.)*.21;
        base+=float3(side*.008*sqrt(max(.0,1.-u*u)),-.009*u,.01+.033*u*body.x);
        p=(bones[55]*float4(base,1.)).xyz;
        y=dot(p,up);
        fibre=9.+u;
    }
    if(fuzz==3) {
        uint digit=i/9;
        uint part=(i/3)%3;
        float u=(float(part)+(endpoint==2?1.:0.))/3.;
        float width=(endpoint==0?-1.:endpoint==1?1.:0.)*.0036*(1.-u);
        float3 pad = cam.z<0 ? float3(-.057,.026,.405) : float3(-.065,.019,.376);
        pad.x += (float(digit)-1.)*(.012+.006*u)-.017;
        pad.y += .004 - .019*u*u + width;
        pad.z += .007 + style[3].w*.032*u - .006*abs(float(digit)-1.);
        p = (bones[cam.z<0?26:27]*float4(pad,1.)).xyz;
        y = dot(p,up);
        fibre = 7.+u;
    }
    float4 pos = float4(dot(p,right)*abs(cam.z), (y-0.37)*cam.w, 0.5-dot(p,eye)*0.35, 1);
    return {pos, n, v.uv, eye, cam.z<0?1.:0.,fibre,normalize(combed),float3(v.p)};
}
fragment float4 fur(Out v [[stage_in]], texture2d<float> tex [[texture(0)]], constant float4& expression [[buffer(0)]],constant float4* style [[buffer(1)]]) {
    constexpr sampler samp(filter::linear, mip_filter::linear);
    if(v.fibre>8.5) return float4(.94,.50,.485,1.);
    if (v.fibre>6.5) return float4(.89,.84,.69,1.);
    if (v.fibre>4.) return float4(.82,.77,.64,1.);
    // Preserve the guard-hair roots and fine markings on the face. The
    // level is constant on a material region so it cannot pump with motion.
    float detail = smoothstep(.384,.514,v.rest.y)*smoothstep(.285,.42,v.rest.z);
    float mip = 1.45-.48*detail;
    float3 base = tex.sample(samp,v.uv,level(mip)).rgb;
    float3 n = normalize(v.n);
    // Curved ridges alter both the silhouette and the light response on
    // lean flanks. Keep the effect under the longer guard hairs.
    float lean = 1.-smoothstep(.5,.83,abs(style[1].w));
    if (lean>0. && v.rest.z>.042 && v.rest.z<.294) {
        float3 r = v.rest;
        float flank = smoothstep(.042,.12,r.z)*(1.-smoothstep(.212,.294,r.z))*
                      smoothstep(.193,.249,r.y)*(1.-smoothstep(.331,.418,r.y))*smoothstep(.038,.082,abs(r.x));
        float a = 143.*(r.z-.34*r.y+.65*(r.y-.315)*(r.y-.315))+2.*sin(12.*r.z);
        n = normalize(n + float3(-v.eye.z,1.3*(r.y-.315)-.34,v.eye.x)*(-.49*lean*flank*sin(a)));
        base *= 1.+lean*flank*(.064*cos(a)-.022);
    }
    float3 sun = normalize(float3(-0.55,0.84,0.63));
    float key = saturate((dot(n,sun)+.32)/1.32);
    float ambient = .611 + .103*n.y;
    float light = ambient + .378*key + .83*v.fibre;
    float lower = 1.-smoothstep(.012,.065,v.rest.y);
    light *= 1.-.17*lower;
    float throat = exp(-dot((v.rest-float3(0,.388,.396))*float3(9.,19.,14.),(v.rest-float3(0,.388,.396))*float3(9.,19.,14.)));
    light *= 1.-.18*throat;
    float luma = dot(base, float3(0.42,0.48,0.10));
    float3 ginger = mix(float3(0.48,0.222,0.094),float3(0.861,0.532,0.282),smoothstep(0.02,0.47,luma));
    ginger = mix(ginger,float3(1.0,0.783,0.483),smoothstep(0.4,0.79,luma));
    float bib = smoothstep(0.58,0.83,luma) * (1.-smoothstep(0.07,0.185,base.r-base.b));
    // A soft edge to the bib, narrower towards the cheeks. Warm the
    // short down that catches the light under the mandible.
    float chin = smoothstep(.33,.412,v.rest.y)*(1.-smoothstep(.435,.49,v.rest.y))
                *smoothstep(.30,.405,v.rest.z);
    float collar = smoothstep(.015,.083,abs(v.rest.x));
    ginger = mix(ginger,float3(1.,0.96,0.85),bib*(1.-chin*(.18+.31*collar)));
    light *= 1.-.14*chin*(.45+.55*collar);
    float keep = max(1.0-smoothstep(0.038,0.153,luma),smoothstep(0.02,0.1,base.g-base.r));
    ginger = mix(ginger,base,keep*smoothstep(.44,.49,v.rest.y)*smoothstep(.425,.48,v.rest.z));
    float rim = 1.-saturate(abs(dot(n,v.eye)));
    float edge = rim*rim*rim*saturate(n.y+0.52);
    float3 color = mix(base * float3(1.08,1.035,0.98),ginger,v.shorthair) * light + edge * float3(0.17,0.12,0.083);
    float strand = dot(normalize(v.flow), normalize(v.eye+sun));
    float sheen = pow(saturate(1.-strand*strand),12.)*saturate(dot(n,sun)+.12);
    color += float3(1.,.86,.68)*sheen*.082;
    float3 p = v.rest;
    // Material-space variation follows the follicle direction and never
    // follows the camera. Two scales, for clumps and short fine fibres.
    float grain = p.y*983. - p.z*602.+p.x*218.+sin(49.*p.z+33.*p.y)*8.;
    float fine = sin(grain+1.6*sin(87.*p.z))*sin(.91*grain+87.*p.z+63.*p.x);
    float velour = .016*fine+.009*sin(1.47*grain+sin(418.*p.z));
    int pattern = int(style[0].w);
    if (pattern>0) {
        float3 pigment = style[0].rgb;
        float3 ivory = float3(.97,.942,.89);
        float belly = 1.-smoothstep(.19,.34,p.y);
        float extremity = max(1.-smoothstep(.033,.183,p.y),smoothstep(.16,.31,-p.z));
        float face = smoothstep(.33,.455,p.z)*smoothstep(.385,.496,p.y);
        float tab = saturate((luma-.09)*1.4);
        float speck = sin(93.*p.z+3.*sin(p.y*49.))*cos(79.*p.y+2.*sin(p.z*39.));
        float spots = smoothstep(.25,.62,speck);
        float body = 1.-smoothstep(.13,.272,p.z)*smoothstep(.22,.37,p.y);
        body *= smoothstep(.065,.19,p.y);
        float3 newCoat = pigment;
        switch(pattern) {
        case 2: newCoat *= .26+1.06*tab; break;
        case 3: case 4:
            newCoat = mix(float3(.94,.858,.75),pigment,max(extremity,face));
            if(pattern==4) newCoat = mix(newCoat,ivory,max(1.-smoothstep(.035,.07,p.y),face*(1.-smoothstep(.005,.041,abs(p.x)))*.56));
            break;
        case 5: newCoat *= mix(.61+.53*tab,1.-.77*spots,body); break;
        case 6: newCoat = mix(pigment,ivory,max(1.-smoothstep(.06,.074,p.y),smoothstep(.34,.412,p.z)*(1.-smoothstep(.357,.47,p.y)))); break;
        case 7: newCoat = mix(ivory,pigment,max(smoothstep(.15,.21,-p.z),smoothstep(.555,.588,p.y))); break;
        case 8: newCoat *= .79+.28*tab+.08*speck; break;
        case 9: newCoat *= .76+.42*tab; break;
        case 10: newCoat *= .95+.04*sin(p.y*260.+4.*cos(p.z*30.)); break;
        case 11: newCoat *= .28+.8*smoothstep(-.74,-.35,sin(p.z*86.+2.*sin(p.y*23.)+sin(p.z*57.))); break;
        case 12: newCoat = mix(pigment,float3(.17,.145,.14),smoothstep(-.08,.08,sin(p.z*18.+cos(p.y*35.))*sin(p.y*19.))); break;
        case 13: newCoat = mix(pigment,ivory,.40*tab+.24*belly); break;
        case 14: {
            // Irregular open rosettes instead of a repeating grid of dashes.
            float2 uv = float2(12.4*p.z-3.1*p.y,16.3*p.y+2.6*p.z);
            uv += .093*float2(sin(99.*p.y+grain*.015),sin(75.*p.z+2.4*sin(23.*p.y)));
            float2 tile = floor(uv);
            float2 f = fract(uv)-.5;
            float seed = fract(sin(dot(tile,float2(34.56,19.41)))*931.34);
            f.x += .19*(seed-.5)+.57*f.y*(seed-.45);
            f.y += .074*cos(8.*seed);
            float radius=length(f*float2(.97,1.14))+.032*sin(15.*f.x+7.*seed)+.021*fine;
            float patch=1.-smoothstep(.28,.39,radius);
            float core=1.-smoothstep(.115,.23,radius+.078*sin(14.*f.x+13.*seed));
            float rosette=1.-.75*patch+.39*core;
            newCoat *= mix(.52+.70*tab,rosette*(.84+.24*tab),body);
            break;
        }
        case 15: newCoat *= .61+.6*tab+.13*speck; break;
        default: break;
        }
        float3 dyed = newCoat*(.83+.28*tab)*light+edge*.15+sheen*.053;
        if(pattern==10) {
            float wrinkles = sin(268.*p.y+2.*sin(p.z*54.))*smoothstep(.41,.5,p.y);
            dyed = newCoat*(.99+.023*wrinkles)*light + .035*edge;
        }
        float nose = 1.-smoothstep(.004,.012,distance(p.yz,v.shorthair>.5?float2(.519,.562):float2(.493,.495)));
        dyed = mix(dyed, float3(.51,.28,.23),nose*.65);
        float features = face*smoothstep(.50,.70,luma)*.18;
        color = mix(dyed, color, features);
    }
    if(pattern!=10) color *= 1.+velour;
    // A soft contact shadow under the jaw and on the inside of the
    // opposite limbs gives depth to the chest as the shoulders roll.
    float nearSide = dot(float3(p.x,0.,0.),v.eye);
    float legs = 1.-smoothstep(.14,.29,p.y);
    float shade = (1.-smoothstep(-.075,.046,nearSide))*legs;
    float socket = smoothstep(.167,.257,p.z)*(1.-smoothstep(.282,.42,p.z))*smoothstep(.097,.205,p.y)*(1.-smoothstep(.211,.36,p.y));
    color *= 1.-.26*shade-.126*socket;
    // Cool diffuse skylight opposite a warm, backlit edge. Compress the
    // brightest coat highlights to keep individual white hairs visible.
    float back = max(0.,dot(n,normalize(float3(.65,.29,-.65))));
    color += float3(.04,.062,.093)*(1.-key)*(.55+.45*n.y);
    color += float3(.19,.132,.066)*back*edge + sheen*float3(.025,.037,.046);
    float bounce = saturate(-n.y)*(.24+.76*smoothstep(.024,.20,p.y));
    color += float3(.083,.055,.036)*bounce*base;
    float inside = (1.-smoothstep(.01,.055,abs(p.x)))*(1.-smoothstep(.18,.29,p.y));
    color *= 1.-.19*inside;
    float3 shoulder = max(color-float3(.84,.84,.84),float3(0.,0.,0.));
    color -= shoulder*shoulder/(shoulder+.15);
    if (p.z<.443 || p.y<.428) return float4(saturate(color*1.04-0.024),1);
    float x = v.shorthair > .5 ? p.x-.002 : p.x-.018;
    float z = v.shorthair > .5 ? p.z-.524 : p.z-.458;
    float2 bridge = float2(x,p.y-(v.shorthair>.5?.518:.493));
    if (z>.021) {
        float leather = max(abs(bridge.x)-bridge.y*.46,abs(bridge.y)*1.58);
        float nostril = 1.-smoothstep(.0016,.0036,length(float2(abs(x)-.008,bridge.y-.0005)));
        float nose = 1.-smoothstep(.010,.014,leather);
        color = mix(color,mix(float3(.79,.42,.35),float3(.19,.084,.064),nostril),nose);
        float pad = exp(-dot((bridge-float2(sign(x)*.025,-.009))*float2(48,76),(bridge-float2(sign(x)*.025,-.009))*float2(48,76)));
        color += pad*.062;
        float lip = bridge.y+.014+.003*cos(103.*x);
        float mouth = length(float2(x*40.,lip*110./max(.17,style[3].z)));
        float tongue = smoothstep(.002,.009,-lip)*style[3].z;
        color = mix(color,mix(float3(.16,.059,.045),float3(.82,.336,.32),tongue),1.-smoothstep(.79,1.12,mouth));
        float ivory=(1.-smoothstep(.001,.0035,abs(abs(x)-.015)+abs(lip-.003)*.29))*style[3].z;
        color=mix(color,float3(.97,.89,.73),ivory);
    }
    float2 eye = float2(abs(x)-(v.shorthair>.5?.036:.033),p.y-(v.shorthair>.5?.557:.534));
    eye.y -= .18*eye.x;
    if(z>-.014 && length(eye)<.019) {
        float d = length(eye*float2(65.,88.));
        float shut = expression.z;
        float2 iris = float2(eye.x,eye.y+shut*.004);
        float3 amber = mix(float3(.19,.16,.061),float3(.75,.72,.32),saturate(.58-iris.y*70.));
        if (pattern>0) amber = style[1].rgb*saturate(.74-iris.y*48.);
        float spokes=sin(36.*atan2(iris.y,iris.x)+2.4*sin(750.*length(iris)));
        amber *= (1.0+.064*spokes)*(1.-.34*smoothstep(.007,.015,length(iris)));
        float aperture = saturate(expression.w+.06*sin(1.7*style[2].y));
        float pupil = length(iris*float2(204.-114.*aperture,88.));
        amber *= 1.-.24*smoothstep(.002,.011,iris.y);
        amber = mix(float3(.055,.041,.024),amber,smoothstep(.73,.97,pupil));
        amber += .76*(1.-smoothstep(.001,.0035,length(iris-float2(-sign(x)*.004,.003))));
        float sky = smoothstep(.0008,.0056,iris.y)*(1.-smoothstep(.009,.013,length(iris)));
        amber += float3(.112,.147,.175)*sky;
        amber += float3(.15,.21,.23)*(1.-smoothstep(.0012,.0038,length(iris-float2(sign(x)*.005,-.003))));
        // Curved upper lid and a shallower lower rim meet at the canthi.
        float span = abs(eye.x)*63.;
        float curve = .0011-.0026*span*span;
        float halfHeight = max(.001,(1.-shut)*(iris.y>curve?.0108:.0087));
        float lid = abs(iris.y-curve)/halfHeight + span*span*(.88+.12*span);
        float3 coat = mix(float3(.59,.47,.33),float3(.91,.57,.29),v.shorthair)*light;
        if(pattern>0) coat=color;
        float arch = eye.y+.0028+eye.x*eye.x*10.;
        float eyelid = (1.-smoothstep(.0007,.0025,abs(arch)))*(1.-smoothstep(.012,.017,abs(eye.x)));
        float closed = smoothstep(.64,.94,shut);
        color = mix(color,coat,smoothstep(.05,.8,shut)*(1.-smoothstep(.75,1.45,d)));
        color = mix(color,mix(amber,float3(.14,.08,.04),saturate(smoothstep(.75,.96,lid)+shut)),1.-smoothstep(.91,1.16,lid));
        color = mix(color,coat,closed*(1.-smoothstep(.8,1.45,d)));
        color = mix(color,float3(.17,.089,.056),closed*eyelid);
    }
    return float4(saturate(color*1.04-0.024),1);
}
