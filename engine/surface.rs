// PRM1 stores the Blender topology, seam-split skin, and three signed
// bind-space offsets (rest, thin, heavy). Never mix a new index buffer
// with an old surface, even if a partial data update was interrupted.
use std::{fs, io::ErrorKind, path::Path};

pub struct Surface {
    pub vertices: Vec<u8>,
    pub indices: Vec<u8>,
    pub shapes: Vec<u8>,
}

impl Surface {
    pub fn load(root: &Path, id: &str, body: &str) -> Result<Self, String> {
        if id.is_empty()
            || id.len() > 8
            || !id.bytes().all(|c| c.is_ascii_alphanumeric())
            || !matches!(body, "Roux" | "Maine")
        {
            return Err("Profil de chat invalide".into());
        }
        let asset = match fs::read(root.join("Meshes").join(format!("{id}.mesh"))) {
            Ok(data) => Self::decode(data, id, body)?,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let read = |s: String| fs::read(root.join(s)).map_err(|e| e.to_string());
                let vertices = read(format!("{body}.verts"))?;
                let indices = read(format!("{body}.indices"))?;
                let form = read(format!("Studio/{id}.form"))?;
                if form.len() != 16 + 6 * (vertices.len() / 52) {
                    return Err("Sculpture incomplète".into());
                }
                let shapes = super::morph::bake(&vertices, &form[16..], body == "Roux");
                Self {
                    vertices,
                    indices,
                    shapes,
                }
            }
            Err(e) => return Err(e.to_string()),
        };
        let n = asset.vertices.len() / 52;
        if n < 200
            || asset.vertices.len() % 52 != 0
            || asset.indices.len() < 12
            || asset.indices.len() % 12 != 0
            || asset
                .indices
                .chunks_exact(4)
                .any(|p| u32::from_le_bytes(p.try_into().unwrap()) as usize >= n)
            || asset.vertices.chunks_exact(52).any(|p| {
                p[32..36].iter().any(|&j| j >= 55)
                    || p.chunks_exact(4).enumerate().any(|(i, f)| {
                        i != 8 && !f32::from_le_bytes(f.try_into().unwrap()).is_finite()
                    })
            })
        {
            return Err("Maillage incompatible".into());
        }
        Ok(asset)
    }

    fn decode(mut data: Vec<u8>, id: &str, body: &str) -> Result<Self, String> {
        let tag =
            |a: &[u8], b: &str| a.starts_with(b.as_bytes()) && a[b.len()..].iter().all(|&x| x == 0);
        if data.len() < 28
            || &data[..4] != b"PRM1"
            || !tag(&data[4..12], id)
            || !tag(&data[12..20], body)
        {
            return Err(format!("Maillage étranger au profil {id}"));
        }
        let n = u32::from_le_bytes(data[20..24].try_into().unwrap()) as u64;
        let k = u32::from_le_bytes(data[24..28].try_into().unwrap()) as u64;
        if data.len() as u64 != 28 + n * 70 + k * 4 {
            return Err(format!("Taille de maillage invalide pour {id}"));
        }
        let shapes = data.split_off(28 + n as usize * 52 + k as usize * 4);
        let indices = data.split_off(28 + n as usize * 52);
        data.drain(..28);
        Ok(Self {
            vertices: data,
            indices,
            shapes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_surfaces_cannot_be_swapped_or_truncated() {
        let mut bytes = b"PRM1Roux\0\0\0\0Roux\0\0\0\0".to_vec();
        bytes.extend(4u32.to_le_bytes());
        bytes.extend(6u32.to_le_bytes());
        bytes.resize(28 + 4 * 70 + 6 * 4, 0);
        let mesh = Surface::decode(bytes.clone(), "Roux", "Roux").unwrap();
        assert_eq!(
            (mesh.vertices.len(), mesh.indices.len(), mesh.shapes.len()),
            (208, 24, 72)
        );
        for (id, body) in [("Roux", "Maine"), ("ABY", "Roux")] {
            assert!(Surface::decode(bytes.clone(), id, body).is_err());
        }
        for end in [0, 27, 28, bytes.len() - 1] {
            assert!(Surface::decode(bytes[..end].to_vec(), "Roux", "Roux").is_err());
        }
    }
}
