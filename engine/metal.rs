use super::*;
use foreign_types::ForeignType;
use metal::*;
use objc::runtime::Object;
type Id = *mut std::ffi::c_void;
#[repr(C)]
struct Pipeline {
    gpu: Id,
    lib: Id,
    vertex: Id,
    fragment: Id,
    format: usize,
    samples: usize,
    alpha: u32,
    depth: bool,
    color: bool,
    specialize: bool,
    material: i32,
}
extern "C" {
    fn ferro_programme(p: *const Pipeline) -> Id;
    fn ferro_profondeur(device: Id, cmp: usize, write: bool) -> Id;
    fn ferro_cible(
        device: Id,
        format: usize,
        w: usize,
        h: usize,
        n: usize,
        mip: usize,
        mode: u32,
    ) -> Id;
}
pub struct Scene {
    q: CommandQueue,
    program: RenderPipelineState,
    z: DepthStencilState,
    ms: Texture,
    depth: Texture,
    color: Texture,
    tex: Texture,
    vertices: Buffer,
    indices: Buffer,
    shape: Buffer,
}
impl Scene {
    pub fn new(mesh: Mesh) -> Result<Self, String> {
        objc::rc::autoreleasepool(|| unsafe {
            let d = Device::system_default().ok_or("Metal indisponible")?;
            let lib =
                d.new_library_with_source(include_str!("chat.metal"), &CompileOptions::new())?;
            let gpu = d.as_ptr().cast();
            let name = |s: &[u8]| -> Id {
                let o: *mut Object = msg_send![class!(NSString),stringWithUTF8String:s.as_ptr()];
                o.cast()
            };
            let fmt = MTLPixelFormat::RGBA8Unorm;
            let pipe = ferro_programme(&Pipeline {
                gpu,
                lib: lib.as_ptr().cast(),
                vertex: name(b"skinMesh\0"),
                fragment: name(b"fur\0"),
                format: fmt as usize,
                samples: 4,
                alpha: 0,
                depth: true,
                color: true,
                specialize: false,
                material: 0,
            });
            let z = ferro_profondeur(gpu, MTLCompareFunction::Less as usize, true);
            if pipe.is_null() || z.is_null() {
                return Err("Pipeline Metal indisponible".into());
            }
            let target = |format: MTLPixelFormat| -> Result<Texture, String> {
                let t = ferro_cible(gpu, format as usize, SIZE, SIZE, 4, 1, 1);
                if t.is_null() {
                    return Err("Cible Metal indisponible".into());
                }
                Ok(Texture::from_ptr(t.cast()))
            };
            let texture = |w: u64, h: u64, mips, usage| {
                let t = TextureDescriptor::new();
                t.set_pixel_format(fmt);
                t.set_width(w);
                t.set_height(h);
                t.set_mipmap_level_count(mips);
                t.set_storage_mode(MTLStorageMode::Shared);
                t.set_usage(usage);
                d.new_texture(&t)
            };
            let q = d.new_command_queue();
            let (w, h) = (mesh.tex.width() as u64, mesh.tex.height() as u64);
            let tex = texture(w, h, 3, MTLTextureUsage::ShaderRead);
            tex.replace_region(
                MTLRegion::new_2d(0, 0, w, h),
                0,
                mesh.tex.as_ptr().cast(),
                w * 4,
            );
            let job = q.new_command_buffer();
            let blit = job.new_blit_command_encoder();
            blit.generate_mipmaps(&tex);
            blit.end_encoding();
            job.commit();
            let buffer = |data: &[u8]| {
                d.new_buffer_with_data(
                    data.as_ptr().cast(),
                    data.len() as u64,
                    MTLResourceOptions::StorageModeShared,
                )
            };
            Ok(Self {
                q,
                program: RenderPipelineState::from_ptr(pipe.cast()),
                z: DepthStencilState::from_ptr(z.cast()),
                ms: target(fmt)?,
                depth: target(MTLPixelFormat::Depth32Float)?,
                color: texture(SIZE as u64, SIZE as u64, 1, MTLTextureUsage::RenderTarget),
                tex,
                vertices: buffer(&mesh.v),
                indices: buffer(&mesh.i),
                shape: buffer(&mesh.shape),
            })
        })
    }
    pub fn draw(&mut self, m: &[f32], dst: &mut [u8]) -> bool {
        objc::rc::autoreleasepool(|| {
            let pass = RenderPassDescriptor::new();
            let c = pass.color_attachments().object_at(0).unwrap();
            c.set_texture(Some(&self.ms));
            c.set_resolve_texture(Some(&self.color));
            c.set_load_action(MTLLoadAction::Clear);
            c.set_clear_color(MTLClearColor::new(0., 0., 0., 0.));
            c.set_store_action(MTLStoreAction::MultisampleResolve);
            let z = pass.depth_attachment().unwrap();
            z.set_texture(Some(&self.depth));
            z.set_clear_depth(1.);
            z.set_load_action(MTLLoadAction::Clear);
            z.set_store_action(MTLStoreAction::DontCare);
            let job = self.q.new_command_buffer();
            let enc = job.new_render_command_encoder(pass);
            enc.set_render_pipeline_state(&self.program);
            enc.set_depth_stencil_state(&self.z);
            enc.set_vertex_buffer(0, Some(&self.vertices), 0);
            enc.set_vertex_buffer(7, Some(&self.shape), 0);
            let palette = super::palette(m);
            enc.set_vertex_bytes(
                8,
                std::mem::size_of_val(&palette) as u64,
                palette.as_ptr().cast(),
            );
            for (slot, at, n) in [
                (1, 0, 912),
                (2, 912, 4),
                (4, 920, 1),
                (5, 916, 4),
                (6, 928, 16),
            ] {
                enc.set_vertex_bytes(slot, n * 4, (&m[at] as *const f32).cast())
            }
            enc.set_fragment_bytes(0, 16, (&m[916] as *const f32).cast());
            enc.set_fragment_bytes(1, 64, (&m[928] as *const f32).cast());
            enc.set_fragment_texture(0, Some(&self.tex));
            for (f, n) in (0u32..).zip(passes(m)) {
                if n == 0 {
                    continue;
                }
                let pass_id = if f == 1 {
                    super::fibres(m, (self.vertices.length() / 52) as u32).0
                } else {
                    f
                };
                enc.set_vertex_bytes(3, 4, (&pass_id as *const u32).cast());
                if f == 0 {
                    enc.draw_indexed_primitives(
                        MTLPrimitiveType::Triangle,
                        self.indices.length() / 4,
                        MTLIndexType::UInt32,
                        &self.indices,
                        0,
                    )
                } else {
                    enc.draw_primitives(
                        MTLPrimitiveType::Triangle,
                        0,
                        if f == 1 {
                            super::fibres(m, (self.vertices.length() / 52) as u32).1 as u64
                        } else {
                            n as u64
                        },
                    )
                }
            }
            enc.end_encoding();
            job.commit();
            job.wait_until_completed();
            if job.status() != MTLCommandBufferStatus::Completed {
                return false;
            }
            self.color.get_bytes(
                dst.as_mut_ptr().cast(),
                SIZE as u64 * 4,
                MTLRegion::new_2d(0, 0, SIZE as u64, SIZE as u64),
                0,
            );
            true
        })
    }
}
