use super::*;
use std::ffi::c_void;
use windows::{
    core::{s, Interface, PCSTR},
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::{Fxc::D3DCompile, *},
            Direct3D11::*,
            Dxgi::Common::*,
        },
    },
};
extern "C" {
    fn ferro_dx_programme(
        ctx: *mut c_void,
        vs: *mut c_void,
        ps: *mut c_void,
        z: *mut c_void,
        raster: *mut c_void,
        blend: *mut c_void,
    );
    fn ferro_dx_lot(ctx: *mut c_void, kind: u32, n: u32, start: u32, count: u32);
}
unsafe fn compile(entry: PCSTR, stage: PCSTR) -> Result<Vec<u8>, String> {
    let source = include_str!(concat!(env!("OUT_DIR"), "/chat.hlsl"));
    let (mut blob, mut error) = (None, None);
    let res = D3DCompile(
        source.as_ptr().cast(),
        source.len(),
        s!("chat.hlsl"),
        None,
        None,
        entry,
        stage,
        0,
        0,
        &mut blob,
        Some(&mut error),
    );
    let bytes = |b: ID3DBlob| {
        std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(), b.GetBufferSize()).to_vec()
    };
    if let Err(e) = res {
        return Err(error
            .map(|err| String::from_utf8_lossy(&bytes(err)).into_owned())
            .unwrap_or_else(|| e.to_string()));
    }
    Ok(bytes(blob.ok_or("HLSL vide")?))
}
pub struct Scene {
    ctx: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    raster: ID3D11RasterizerState,
    ms: ID3D11Texture2D,
    target: ID3D11RenderTargetView,
    depth: ID3D11DepthStencilView,
    resolve: ID3D11Texture2D,
    read: ID3D11Texture2D,
    params: ID3D11Buffer,
    mesh: [Option<ID3D11ShaderResourceView>; 2],
    albedo: ID3D11ShaderResourceView,
    indices: ID3D11Buffer,
    verts: u32,
    n: u32,
}
impl Scene {
    pub fn new(mesh: Mesh) -> Result<Self, String> {
        unsafe {
            let (mut device, mut ctx) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )
            .map_err(|e| e.to_string())?;
            let d = device.ok_or("D3D11 indisponible")?;
            let ctx = ctx.ok_or("Contexte D3D11 indisponible")?;
            macro_rules! create{($method:ident,$($arg:expr),*)=>{{
 let mut v=None;d.$method($($arg,)*Some(&mut v)).map_err(|e|e.to_string())?;
 v.ok_or(stringify!($method))?
 }}}
            let vs = create!(
                CreateVertexShader,
                &compile(s!("mainVS"), s!("vs_5_0"))?,
                None
            );
            let ps = create!(
                CreatePixelShader,
                &compile(s!("mainPS"), s!("ps_5_0"))?,
                None
            );
            let raster = create!(
                CreateRasterizerState,
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    MultisampleEnable: true.into(),
                    ..Default::default()
                }
            );
            let sampler = create!(
                CreateSamplerState,
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxAnisotropy: 1,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                }
            );
            let desc = D3D11_TEXTURE2D_DESC {
                Width: SIZE as u32,
                Height: SIZE as u32,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 4,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let ms = create!(CreateTexture2D, &desc, None);
            let target = create!(CreateRenderTargetView, &ms, None);
            let z = create!(
                CreateTexture2D,
                &D3D11_TEXTURE2D_DESC {
                    Format: DXGI_FORMAT_D32_FLOAT,
                    BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
                    ..desc
                },
                None
            );
            let depth = create!(CreateDepthStencilView, &z, None);
            let plain = D3D11_TEXTURE2D_DESC {
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BindFlags: 0,
                ..desc
            };
            let resolve = create!(CreateTexture2D, &plain, None);
            let read = create!(
                CreateTexture2D,
                &D3D11_TEXTURE2D_DESC {
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..plain
                },
                None
            );
            let tex = create!(
                CreateTexture2D,
                &D3D11_TEXTURE2D_DESC {
                    Width: mesh.tex.width(),
                    Height: mesh.tex.height(),
                    MipLevels: 3,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                    MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                    ..plain
                },
                None
            );
            ctx.UpdateSubresource(
                &tex,
                0,
                None,
                mesh.tex.as_ptr().cast(),
                mesh.tex.width() * 4,
                0,
            );
            let albedo = create!(CreateShaderResourceView, &tex, None);
            ctx.GenerateMips(&albedo);
            let params = create!(
                CreateBuffer,
                &D3D11_BUFFER_DESC {
                    ByteWidth: ((948 + super::PALETTE_LEN) * 4) as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None
            );
            let buffer =
                |ptr: *const c_void, len: usize, stride: u32| -> Result<ID3D11Buffer, String> {
                    let init = D3D11_SUBRESOURCE_DATA {
                        pSysMem: ptr,
                        ..Default::default()
                    };
                    let desc = D3D11_BUFFER_DESC {
                        ByteWidth: len as u32,
                        Usage: D3D11_USAGE_IMMUTABLE,
                        BindFlags: if stride == 0 {
                            D3D11_BIND_INDEX_BUFFER.0
                        } else {
                            D3D11_BIND_SHADER_RESOURCE.0
                        } as u32,
                        MiscFlags: if stride == 0 {
                            0
                        } else {
                            D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as u32
                        },
                        StructureByteStride: stride,
                        ..Default::default()
                    };
                    Ok(create!(CreateBuffer, &desc, Some(&init)))
                };
            let verts = (mesh.v.len() / 52) as u32;
            let mut shapes = Vec::<i32>::with_capacity(verts as usize * 12);
            for chunk in mesh.shape.chunks_exact(6) {
                for p in chunk.chunks_exact(2) {
                    shapes.push(i16::from_le_bytes([p[0], p[1]]) as i32)
                }
                shapes.push(0)
            }
            let vb = buffer(mesh.v.as_ptr().cast(), mesh.v.len(), 52)?;
            let form = buffer(shapes.as_ptr().cast(), shapes.len() * 4, 16)?;
            let mut srv = D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_UNKNOWN,
                ViewDimension: D3D_SRV_DIMENSION_BUFFER,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Buffer: D3D11_BUFFER_SRV {
                        Anonymous1: D3D11_BUFFER_SRV_0 { FirstElement: 0 },
                        Anonymous2: D3D11_BUFFER_SRV_1 { NumElements: verts },
                    },
                },
            };
            let vertex = create!(CreateShaderResourceView, &vb, Some(&srv));
            srv.Anonymous.Buffer.Anonymous2.NumElements = verts * 3;
            let shape = create!(CreateShaderResourceView, &form, Some(&srv));
            let indices = buffer(mesh.i.as_ptr().cast(), mesh.i.len(), 0)?;
            Ok(Self {
                ctx,
                vs,
                ps,
                sampler,
                raster,
                ms,
                target,
                depth,
                resolve,
                read,
                params,
                mesh: [Some(vertex), Some(shape)],
                albedo,
                indices,
                verts,
                n: (mesh.i.len() / 4) as u32,
            })
        }
    }
    pub fn draw(&mut self, m: &[f32], dst: &mut [u8]) -> bool {
        unsafe {
            let c = &self.ctx;
            c.RSSetViewports(Some(&[D3D11_VIEWPORT {
                Width: SIZE as f32,
                Height: SIZE as f32,
                MaxDepth: 1.,
                ..Default::default()
            }]));
            c.OMSetRenderTargets(Some(&[Some(self.target.clone())]), &self.depth);
            c.ClearRenderTargetView(&self.target, &[0.; 4]);
            c.ClearDepthStencilView(&self.depth, D3D11_CLEAR_DEPTH.0, 1., 0);
            ferro_dx_programme(
                c.as_raw(),
                self.vs.as_raw(),
                self.ps.as_raw(),
                std::ptr::null_mut(),
                self.raster.as_raw(),
                std::ptr::null_mut(),
            );
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetIndexBuffer(&self.indices, DXGI_FORMAT_R32_UINT, 0);
            c.VSSetShaderResources(0, Some(&self.mesh));
            c.PSSetShaderResources(2, Some(&[Some(self.albedo.clone())]));
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.VSSetConstantBuffers(0, Some(&[Some(self.params.clone())]));
            c.PSSetConstantBuffers(0, Some(&[Some(self.params.clone())]));
            let mut frame = [0f32; 948 + super::PALETTE_LEN];
            frame[948..].copy_from_slice(&super::palette(m));
            frame[..944].copy_from_slice(m);
            for (f, n) in (0u32..).zip(passes(m)) {
                if n == 0 {
                    continue;
                }
                frame[944] = f32::from_bits(if f == 1 {
                    super::fibres(m, self.verts).0
                } else {
                    f
                });
                c.UpdateSubresource(&self.params, 0, None, frame.as_ptr().cast(), 0, 0);
                ferro_dx_lot(
                    c.as_raw(),
                    u32::from(f == 0),
                    match f {
                        0 => self.n,
                        1 => super::fibres(m, self.verts).1,
                        _ => n,
                    },
                    0,
                    0,
                );
            }
            c.OMSetRenderTargets(None, None);
            c.ResolveSubresource(&self.resolve, 0, &self.ms, 0, DXGI_FORMAT_R8G8B8A8_UNORM);
            c.CopyResource(&self.read, &self.resolve);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            if c.Map(&self.read, 0, D3D11_MAP_READ, 0, Some(&mut map))
                .is_err()
            {
                return false;
            }
            for (i, line) in dst.chunks_exact_mut(SIZE * 4).enumerate() {
                std::ptr::copy_nonoverlapping(
                    map.pData.cast::<u8>().add(i * map.RowPitch as usize),
                    line.as_mut_ptr(),
                    SIZE * 4,
                )
            }
            c.Unmap(&self.read, 0);
            true
        }
    }
}
