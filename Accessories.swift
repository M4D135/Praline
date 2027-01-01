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
                    if(motion.y==0.) {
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
        for kind in ["laine", "plume"] {
            for i in 0..<48 {
                try autoreleasepool {
                    let cmd = queue.makeCommandBuffer()!
                    let encoder = cmd.makeRenderCommandEncoder(descriptor: pass)!
                    encoder.setRenderPipelineState(pipeline)
                    encoder.setDepthStencilState(depth)
                    var input = SIMD2<Float>(Float(i) * 2 * Float.pi / 48, kind == "laine" ? 0 : 1)
                    encoder.setVertexBytes(&input, length: 8, index: 0)
                    encoder.drawPrimitives(
                        type: .triangle, vertexStart: 0,
                        vertexCount: 6 * (kind == "laine" ? 112 * 9 * 11 * 11 : 338 * 10 * 6))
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
