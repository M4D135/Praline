// Portabilité Direct3D. Maintenir une seule version des déformations, de la
// lumière et des pelages. Seules les déclarations du pilote sont différentes.
use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=chat.metal");
    let source = include_str!("chat.metal");
    let mut out = String::from(
        r#"
struct Vertex { float3 p,n; float2 uv; uint joints; float4 w; };
struct Out { float4 pos:SV_POSITION; float3 n:TEXCOORD0; float2 uv:TEXCOORD1;
 float3 eye:TEXCOORD2; float shorthair:TEXCOORD3; float fibre:TEXCOORD4;
 float3 flow:TEXCOORD5; float3 rest:TEXCOORD6; };
cbuffer Frame:register(b0){
 column_major float4x4 bones[57];
 float4 cam, expression, surfaceInfo, extra;
 float4 style[4];
 uint fuzz;
 float4 dq[114];
};
StructuredBuffer<Vertex> mesh:register(t0);
StructuredBuffer<int4> shape:register(t1);
Texture2D tex:register(t2);
SamplerState samp:register(s0);
Out mainVS(uint i:SV_VertexID){
    float floorY = surfaceInfo.x;
"#,
    );
    let (_, body) = source.split_once("[[buffer(8)]]) {").unwrap();
    for line in body.lines() {
        let mut line = line.to_string();
        if line.starts_with("fragment ") {
            line = "float4 mainPS(Out v):SV_Target {".into();
        }
        if line.contains("constexpr sampler") {
            continue;
        }
        if line.contains("Vertex v = mesh") {
            line.push_str(" uint4 joints = (v.joints >> uint4(0,8,16,24)) & 255u;");
        }
        if line.contains("return {pos") {
            line = line
                .replace("return {pos", "Out o = {pos")
                .replace("};", "}; return o;");
        }
        if line.contains("float tail = dot") {
            line = "    float tail = dot(float4(joints >= 50u),v.w);".into();
        }
        if let Some((a, b)) = line.split_once("*float4(") {
            let split = a.rfind('(').unwrap() + 1;
            line = format!("{}mul({},float4({}", &a[..split - 1], &a[split..], b);
        }
        for (a, b) in [
            ("float3(shape[3*i])", "(float3)shape[3*i].xyz"),
            (
                "float3(shape[3*i+(mass<0.?1:2)])",
                "(float3)shape[3*i+(mass<0.?1:2)].xyz",
            ),
            ("v.j.", "joints."),
            ("v.j[", "joints["),
            ("mix(", "lerp("),
            ("powr(", "pow("),
            ("float3(.01)", "0.01.xxx"),
            (
                "tex.sample(samp,v.uv,level(mip))",
                "tex.SampleLevel(samp,v.uv,mip)",
            ),
            ("fract(", "frac("),
            ("float3(v.n)", "v.n"),
            ("float3(v.p)", "v.p"),
            ("float3(random)", "random"),
            ("float4(v.w)", "v.w"),
            ("if (fuzz)", "if (fuzz!=0)"),
        ] {
            line = line.replace(a, b);
        }
        out.push_str(&line);
        out.push('\n');
    }
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("chat.hlsl"),
        out,
    )
    .unwrap();
}
