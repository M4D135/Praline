// Feed the same neutral and body-condition surfaces to Blender and legacy clients.
#[path = "../engine/morph.rs"]
mod morph;
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};
fn main() -> io::Result<()> {
    let a: Vec<_> = env::args().collect();
    let data = Path::new(&a[1]);
    let v = fs::read(data.join(format!("{}.verts", a[2])))?;
    let shape = fs::read(data.join(format!("Studio/{}.form", a[3])))?;
    assert_eq!(shape.len(), 16 + 6 * (v.len() / 52));
    io::stdout().write_all(&morph::bake(&v, &shape[16..], a[2] == "Roux"))
}
