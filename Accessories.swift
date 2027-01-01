// Bake the yarn and feather as meshes. The light stays in world space while the prop moves.
import AppKit
import MetalKit
import simd

@main enum Props {
    static func main() throws {
        let gpu = MTLCreateSystemDefaultDevice()!
        let library = try gpu.makeLibrary(
            source: """
                #include <metal_stdlib>
                using namespace metal;
                struct Surface { float4 position [[position]]; float3 normal; float3 albedo; float2 st; };
                float2 rot(float2 v,float a) { return float2(v.x*cos(a)-v.y*sin(a),v.x*sin(a)+v.y*cos(a)); }
                vertex Surface toy(uint id [[vertex_id]],constant float2& motion [[buffer(0)]]) {
                    int k = id%6;
                    uint cell = id/6;
                    float du = k==1||k==2||k==4 ? 1:0;
                    float dv = k==2||k==4||k==5 ? 1:0;
                    float3 p,n,c;
                    float2 st;
                    if(motion.y==4.) {
                        // Paired, ridged leaves of the catnip sprig.
                        uint leaf=cell/(24*12);
                        float a=(float(leaf)*2.39996);
                        float t=(float(cell%24)+du)/24.;
                        float u=(float((cell/24)%12)+dv)/6.-1.;
                        float radius=sin(3.141593*t)*(.185+.018*cos(54.*t));
                        float2 xy=rot(float2((.59+.14*sin(a*4.))*t,u*radius),a);
                        p=float3(xy.x,.04+.18*t+.12*sin(3.14*t)-.06*abs(u)+.014*leaf,xy.y);
                        n=normalize(float3(-xy.x,.92,xy.y-.12));
                        p.yz=rot(p.yz,.41); n.yz=rot(n.yz,.41);
                        c=mix(float3(.075,.27,.15),float3(.52,.75,.22),.28+.23*sin(a)+.38*t);
                        if(abs(u)<.01)c=float3(.62,.81,.39);
                        st=float2(t*33.,u*18.);
                    } else if (motion.y>=2.) {
                        // A turned ceramic profile, glazed lip, foot and interior, viewed from above.
                        bool wet = motion.y==3.;
                        float fill = 1.-motion.x/12.;
                        float3 glaze = wet ? float3(.13,.51,.61) : float3(.84,.24,.135);
                        float3 cream = float3(.99,.88,.72);
                        if(cell<128*12) {
                            uint line=cell/128;
                            float u=(float(cell%128)+du)*6.283185/128.;
                            float2 profile[13]={float2(0,-.25),float2(.75,-.25),float2(.85,-.228),float2(.88,-.18),
                                float2(.875,-.142),float2(.76,.11),float2(.76,.145),float2(.736,.173),
                                float2(.68,.175),float2(.653,.149),float2(.58,-.09),float2(.51,-.137),float2(0,-.137)};
                            float2 point=mix(profile[line],profile[line+1],dv);
                            float2 diff=profile[line+1]-profile[line];
                            p=float3(cos(u)*point.x,point.y,sin(u)*point.x);
                            n=normalize(float3(cos(u)*diff.y,-diff.x,sin(u)*diff.y));
                            c = line==2 ? glaze*.73 : line>=5 ? cream : glaze;
                            float2 mark=float2(asin(cos(u))*.77,point.y+.017);
                            if (line==4) {
                                float pad=length(mark*float2(1.,1.24)+float2(0,.039));
                                float toe=length(float2(abs(mark.x)-.066,mark.y-.019));
                                float dot1=length(float2(abs(mark.x)-.022,mark.y-.05));
                                if(pad<.057||toe<.022||dot1<.021)c=cream;
                            }
                        } else if(wet) {
                            float u=(float(cell%128)+du)*6.283185/128.;
                            float r=(float((cell-1536)/128)+dv)/30.*(.585+.071*fill);
                            float wave=sin(28.*r+motion.x*2.7);
                            p=float3(cos(u)*r,-.107+.245*fill+.006*wave,sin(u)*r);
                            n=normalize(float3(.14*wave*cos(u),1.,.14*wave*sin(u)));
                            c=mix(float3(.09,.48,.68),float3(.57,.91,1.),.38+.33*wave+.2*cos(u));
                        } else {
                            uint pellet = (cell-1536)/(12*8);
                            float u=(float(cell%12)+du)*6.283185/12.;
                            float v=(float(((cell-1536)/12)%8)+dv)*3.141593/8.;
                            float angle=float(pellet)*2.39996;
                            float r=.535*sqrt(fract(float(pellet)*.01741));
                            float3 center=float3(cos(angle)*r,-.081+.121*float(pellet/57)+.036*sin(7.*angle),sin(angle)*r);
                            if (float(pellet)>=171.*fill) center.y=-.14;
                            n=float3(cos(u)*sin(v),cos(v),sin(u)*sin(v));
                            p=center+n*float3(.089,.078,.09)*(float(pellet)>=171.*fill?0.:1.);
                            c=mix(float3(.33,.117,.037),float3(.82,.415,.148),.48+.42*sin(angle*2.4));
                        }
                        p.yz=rot(p.yz,.348); n.yz=rot(n.yz,.348);
                        st=float2(0.,3.141593/2.);
                    } else if(motion.y==0.) {
                        // Eleven overlaid windings of twisted yarn, each modelled as a helical tube.
                        uint loop = cell/(112*9);
                        uint group = loop/11;
                        float a = (float(cell%112)+du)*6.283185/112.;
                        float b = (float((cell/112)%9)+dv)*6.283185/9.;
                        float r = .69+float(group)*.016;
                        float lat = (float(loop%11)-5.)*.095+.063*sin(a*2.+group*.79);
                        float3 outward = float3(cos(a)*cos(lat),sin(a)*cos(lat),sin(lat));
                        float3 across = float3(-cos(a)*sin(lat),-sin(a)*sin(lat),cos(lat));
                        n = outward*cos(b)+across*sin(b);
                        p = outward*r+n*.048;
                        p.yz=rot(p.yz,group*1.72+.35); n.yz=rot(n.yz,group*1.72+.35);
                        p.xz=rot(p.xz,group*2.39); n.xz=rot(n.xz,group*2.39);
                        p.xy=rot(p.xy,motion.x); n.xy=rot(n.xy,motion.x);
                        p.xz=rot(p.xz,.29); n.xz=rot(n.xz,.29);
                        c=mix(float3(.65,.066,.17),float3(1.,.32,.42),.63+.32*sin(loop*.31));
                        c*=.77+.23*cos(b);
                        st=float2(b*4.+a*83.,a*373.+b*7.);
                    } else {
                        // Branched feather barbs flex along the rachis. The spine is a round taper.
                        uint strand = cell/(10*6);
                        float t = (float(cell%10)+du)/10.;
                        float a = (float((cell/10)%6)+dv)*6.283185/6.;
                        float q = float(strand%161)/160.;
                        float side = strand<161 ? -1. : 1.;
                        float f = q*.85+.09;
                        float spread = .315*powr(max(.001,sin(q*3.14159)),.65)*(.94+.05*cos(strand*12.23));
                        float x = side*spread*t;
                        float y = f + (.17-.10*q)*t;
                        float r = (.013-.009*t)*(1.-.52*q);
                        if(strand>=322){ y=(float(strand-322)+t)/16.; x=0.; r=.018-.014*y; }
                        float bend = sin(motion.x)*.18;
                        p=float3(x+.18*sin(y*3.14)+bend*y*y,(y-.5)*1.75,.15*sin(y*4.)+.18*x*x);
                        n=float3(cos(a),0,sin(a));
                        p+=n*r;
                        p.xz=rot(p.xz,.51*sin(motion.x)); n.xz=rot(n.xz,.51*sin(motion.x));
                        p.xy=rot(p.xy,-.39+.32*sin(motion.x)); n.xy=rot(n.xy,-.39+.32*sin(motion.x));
                        c=mix(float3(.07,.22,.37),float3(.12,.79,.78),q);
                        c=mix(c,float3(1.,.76,.39),smoothstep(.72,.86,q));
                        c*=.76+.18*sin(q*48.+2.*x)+.09*sin(q*220.);
                        if(strand>=322) c=float3(.88,.68,.49);
                        st=float2(t*9.,q*20.);
                    }
                    return {float4(p.xy,.5-.42*p.z,1),n,c,st};
                }
                fragment float4 fibre(Surface s [[stage_in]]) {
                    float3 normal=normalize(s.normal);
                    float3 light=normalize(float3(-.6,.89,.54));
                    float3 rim=normalize(float3(-.5,.4,1.));
                    float shine=.19*pow(saturate(dot(normal,rim)),12.);
                    float fuzz=.09*sin(s.st.x)+.05*cos(s.st.y);
                    return float4(s.albedo*(.62+fuzz+.53*saturate(dot(normal,light)))+shine,1);
                }
                """, options: nil)
        let v = "toy" as NSString
        let f = "fibre" as NSString
        var setup = FerroPipeline(
            gpu: .passUnretained(gpu), library: .passUnretained(library), vertex: .passUnretained(v),
            fragment: .passUnretained(f), format: MTLPixelFormat.rgba8Unorm.rawValue, samples: 4, alpha: 0, depth: true,
            color: true, specialize: false, material: 0)
        let pipeline = ferro_programme(&setup)!
        let depth = ferro_profondeur(gpu, MTLCompareFunction.less.rawValue, true)!
        let queue = gpu.makeCommandQueue()!
        let side = 240
        let desc = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .rgba8Unorm, width: side, height: side, mipmapped: false)
        desc.usage = .renderTarget
        let texture = gpu.makeTexture(descriptor: desc)!
        let pass = MTLRenderPassDescriptor()
        let color = pass.colorAttachments[0]!
        color.texture = ferro_cible(gpu, desc.pixelFormat.rawValue, UInt(side), UInt(side), 4, 1, 1)!
        color.resolveTexture = texture
        color.storeAction = .multisampleResolve
        color.loadAction = .clear
        color.clearColor = MTLClearColorMake(0, 0, 0, 0)
        pass.depthAttachment.texture = ferro_cible(
            gpu, MTLPixelFormat.depth32Float.rawValue, UInt(side), UInt(side), 4, 1, 1)!
        pass.depthAttachment.loadAction = .clear
        pass.depthAttachment.storeAction = .dontCare
        for (type, kind) in ["laine", "plume", "repas", "eau", "cataire"].enumerated() {
            if CommandLine.arguments.contains("--bowls") && type < 2 { continue }
            let cells = [112 * 9 * 11 * 11, 338 * 10 * 6, 1536 + 12 * 8 * 171, 1536 + 128 * 30, 24 * 12 * 13][type]
            for i in 0..<(type == 4 ? 1 : type >= 2 ? 13 : 48) {
                try autoreleasepool {
                    let cmd = queue.makeCommandBuffer()!
                    let encoder = cmd.makeRenderCommandEncoder(descriptor: pass)!
                    encoder.setRenderPipelineState(pipeline)
                    encoder.setDepthStencilState(depth)
                    var input = SIMD2<Float>(type >= 2 ? Float(i) : Float(i) * 2 * Float.pi / 48, Float(type))
                    encoder.setVertexBytes(&input, length: 8, index: 0)
                    encoder.drawPrimitives(
                        type: .triangle, vertexStart: 0,
                        vertexCount: 6 * cells)
                    encoder.endEncoding()
                    cmd.commit()
                    cmd.waitUntilCompleted()
                    precondition(cmd.status == .completed)
                    let image = NSBitmapImageRep(
                        bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8, samplesPerPixel: 4,
                        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: side * 4,
                        bitsPerPixel: 32)!
                    texture.getBytes(
                        image.bitmapData!, bytesPerRow: side * 4, from: MTLRegionMake2D(0, 0, side, side),
                        mipmapLevel: 0)
                    try image.representation(using: .png, properties: [:])!.write(
                        to: URL(fileURLWithPath: "Jouets/\(kind)-\(i).png"))
                }
            }
        }
    }
}
