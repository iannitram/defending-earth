//! Graphics Phase 4 compact binary `.dem` model & animation container (`DEM1` v1).
//!
//! Window-free, zero-external-crate loader, serializer, scale-sheet validator, `24 Hz` bone-palette
//! evaluator, and CPU 4-weight skinned `gfx::Geo` emitter enforcing `DEM_MAX_VERTS = 60,000`
//! (strictly below `miniquad`'s `u16::MAX = 65,535` drawcall limit) and `DEM_MAX_BONES = 48`.

use macroquad::models::Vertex;
use macroquad::prelude::*;

pub const DEM_MAGIC: [u8; 4] = *b"DEM1";
pub const DEM_VERSION: u32 = 1;
pub const DEM_HEADER_BYTES: usize = 96;
pub const DEM_MAX_VERTS: usize = 60_000;
pub const DEM_MAX_INDICES: usize = 400_000;
pub const DEM_MAX_BONES: usize = 48;
pub const DEM_MAX_CLIPS: usize = 64;
pub const DEM_MAX_FRAMES_PER_CLIP: usize = 2_400;
pub const DEM_ANIM_HZ: f32 = 24.0;
pub const DEM_FLAG_SKINNED: u16 = 0x0001;

/// Exact 32-byte static vertex record (`12 + 4 + 4 + 1 + 1 + 2 + 4 + 2 + 2 = 32 B`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DemStaticVertex {
    pub pos: [f32; 3],
    pub normal_i8: [i8; 4],
    pub uv: [u16; 2],
    pub ao: u8,
    pub mat: u8,
    pub tint_mask: u16,
    pub color_rgba: [u8; 4],
    pub emissive_gain_u16: u16,
    pub reserved: u16,
}

/// Exact 40-byte skinned vertex record (`32 B` base + `4 B` joints + `4 B` weights).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DemSkinnedVertex {
    pub base: DemStaticVertex,
    pub joints: [u8; 4],
    pub weights: [u8; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DemLodSubmesh {
    pub first_index: u32,
    pub index_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DemBone {
    pub parent: i8,
    pub rest_matrix: [[f32; 4]; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct DemAnimClip {
    pub name: String,
    pub frame_count: u16,
    pub bone_frames: Vec<[[f32; 4]; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DemVertices {
    Static(Vec<DemStaticVertex>),
    Skinned(Vec<DemSkinnedVertex>),
}

impl DemVertices {
    pub fn len(&self) -> usize {
        match self {
            DemVertices::Static(v) => v.len(),
            DemVertices::Skinned(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn is_skinned(&self) -> bool {
        matches!(self, DemVertices::Skinned(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DemModel {
    pub scale_id: String,
    pub footprint: [u8; 2],
    pub aabb_min: [f32; 3],
    pub aabb_max: [f32; 3],
    pub vertices: DemVertices,
    pub indices: Vec<u16>,
    pub lod0: DemLodSubmesh,
    pub lod1: DemLodSubmesh,
    pub bones: Vec<DemBone>,
    pub clips: Vec<DemAnimClip>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DemError {
    BadMagic([u8; 4]),
    UnsupportedVersion(u32),
    UnexpectedEof,
    TrailingBytes(usize),
    InvalidAsciiText,
    InvalidFlags(u16),
    InvalidFootprint([u8; 2]),
    InvalidAabb,
    NonFiniteFloat,
    TooManyVertices(u32),
    TooManyIndices(u32),
    IndicesNotTriangles(usize),
    IndexOutOfRange { index: u16, vertex_count: usize },
    InvalidLodRange,
    TooManyBones(u8),
    SkinnedWithoutBones,
    InvalidBoneParent { bone: usize, parent: i8 },
    JointOutOfRange { vertex: usize, joint: u8, bone_count: usize },
    TooManyClips(u8),
    InvalidClipFrameCount(u16),
    VertexBufferOverflow { current: usize, added: usize, max: usize },
}

pub fn quantize_normal(n: Vec3, handedness: i8) -> [i8; 4] {
    let u = n.try_normalize().unwrap_or(Vec3::Y);
    let q = |v: f32| -> i8 { (v.clamp(-1.0, 1.0) * 127.0).round().clamp(-127.0, 127.0) as i8 };
    [q(u.x), q(u.y), q(u.z), handedness]
}

pub fn decode_normal(q: [i8; 4]) -> Vec3 {
    vec3(q[0] as f32 / 127.0, q[1] as f32 / 127.0, q[2] as f32 / 127.0)
        .try_normalize()
        .unwrap_or(Vec3::Y)
}

pub fn quantize_uv(uv: Vec2) -> [u16; 2] {
    let q = |v: f32| -> u16 { (v.clamp(0.0, 1.0) * 65535.0).round().clamp(0.0, 65535.0) as u16 };
    [q(uv.x), q(uv.y)]
}

pub fn decode_uv(q: [u16; 2]) -> Vec2 {
    vec2(q[0] as f32 / 65535.0, q[1] as f32 / 65535.0)
}

/// Packs a bone palette (`N` `3x4` row-major affine matrices) into `3 * N` `RGBA32F` texels
/// (`[f32; 4]` rows) ready for `Slot 11 BonePalette` texture upload.
pub fn pack_palette_rgba32f(palette: &[[[f32; 4]; 3]]) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(palette.len() * 3);
    for m in palette {
        out.push(m[0]);
        out.push(m[1]);
        out.push(m[2]);
    }
    out
}

fn encode_fixed_ascii<const N: usize>(s: &str) -> Result<[u8; N], DemError> {
    if s.len() > N || !s.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        return Err(DemError::InvalidAsciiText);
    }
    let mut buf = [0u8; N];
    buf[..s.len()].copy_from_slice(s.as_bytes());
    Ok(buf)
}

fn decode_fixed_ascii(slice: &[u8]) -> Result<String, DemError> {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    if slice[end..].iter().any(|&b| b != 0) {
        return Err(DemError::InvalidAsciiText);
    }
    let text = &slice[..end];
    if !text.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
        return Err(DemError::InvalidAsciiText);
    }
    String::from_utf8(text.to_vec()).map_err(|_| DemError::InvalidAsciiText)
}

struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], DemError> {
        let end = self.pos.checked_add(n).ok_or(DemError::UnexpectedEof)?;
        if end > self.data.len() {
            return Err(DemError::UnexpectedEof);
        }
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, DemError> {
        Ok(self.take(1)?[0])
    }

    fn i8(&mut self) -> Result<i8, DemError> {
        Ok(self.u8()? as i8)
    }

    fn u16(&mut self) -> Result<u16, DemError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, DemError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32_raw(&mut self) -> Result<f32, DemError> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32_finite(&mut self) -> Result<f32, DemError> {
        let v = self.f32_raw()?;
        if !v.is_finite() {
            return Err(DemError::NonFiniteFloat);
        }
        Ok(v)
    }

    fn mat3x4(&mut self) -> Result<[[f32; 4]; 3], DemError> {
        let mut m = [[0.0f32; 4]; 3];
        for row in &mut m {
            for cell in row.iter_mut() {
                *cell = self.f32_finite()?;
            }
        }
        Ok(m)
    }
}

fn write_mat3x4(out: &mut Vec<u8>, m: &[[f32; 4]; 3]) -> Result<(), DemError> {
    for row in m {
        for &v in row {
            if !v.is_finite() {
                return Err(DemError::NonFiniteFloat);
            }
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    Ok(())
}

fn write_static_vertex(out: &mut Vec<u8>, v: &DemStaticVertex) -> Result<(), DemError> {
    for &p in &v.pos {
        if !p.is_finite() {
            return Err(DemError::NonFiniteFloat);
        }
        out.extend_from_slice(&p.to_le_bytes());
    }
    for &n in &v.normal_i8 {
        out.push(n as u8);
    }
    out.extend_from_slice(&v.uv[0].to_le_bytes());
    out.extend_from_slice(&v.uv[1].to_le_bytes());
    out.push(v.ao);
    out.push(v.mat);
    out.extend_from_slice(&v.tint_mask.to_le_bytes());
    out.extend_from_slice(&v.color_rgba);
    out.extend_from_slice(&v.emissive_gain_u16.to_le_bytes());
    out.extend_from_slice(&v.reserved.to_le_bytes());
    Ok(())
}

fn read_static_vertex(r: &mut ByteReader<'_>) -> Result<DemStaticVertex, DemError> {
    let pos = [r.f32_finite()?, r.f32_finite()?, r.f32_finite()?];
    let normal_i8 = [r.i8()?, r.i8()?, r.i8()?, r.i8()?];
    let uv = [r.u16()?, r.u16()?];
    let ao = r.u8()?;
    let mat = r.u8()?;
    let tint_mask = r.u16()?;
    let c = r.take(4)?;
    let color_rgba = [c[0], c[1], c[2], c[3]];
    let emissive_gain_u16 = r.u16()?;
    let reserved = r.u16()?;
    Ok(DemStaticVertex {
        pos,
        normal_i8,
        uv,
        ao,
        mat,
        tint_mask,
        color_rgba,
        emissive_gain_u16,
        reserved,
    })
}

impl DemModel {
    /// Structural validation of vertex/index caps, LOD submesh ranges, bone topology, and AABB bounds.
    pub fn validate(&self) -> Result<(), DemError> {
        let _ = encode_fixed_ascii::<32>(&self.scale_id)?;
        if self.footprint[0] == 0 || self.footprint[1] == 0 || self.footprint[0] > 8 || self.footprint[1] > 8 {
            return Err(DemError::InvalidFootprint(self.footprint));
        }
        for axis in 0..3 {
            if !self.aabb_min[axis].is_finite()
                || !self.aabb_max[axis].is_finite()
                || self.aabb_min[axis] > self.aabb_max[axis]
            {
                return Err(DemError::InvalidAabb);
            }
        }

        let vcount = self.vertices.len();
        if vcount > DEM_MAX_VERTS || vcount > u16::MAX as usize {
            return Err(DemError::TooManyVertices(vcount as u32));
        }
        if self.indices.len() > DEM_MAX_INDICES {
            return Err(DemError::TooManyIndices(self.indices.len() as u32));
        }
        if !self.indices.len().is_multiple_of(3) {
            return Err(DemError::IndicesNotTriangles(self.indices.len()));
        }
        for &idx in &self.indices {
            if (idx as usize) >= vcount {
                return Err(DemError::IndexOutOfRange { index: idx, vertex_count: vcount });
            }
        }

        for lod in [self.lod0, self.lod1] {
            if lod.index_count % 3 != 0 {
                return Err(DemError::InvalidLodRange);
            }
            let end = (lod.first_index as usize)
                .checked_add(lod.index_count as usize)
                .ok_or(DemError::InvalidLodRange)?;
            if end > self.indices.len() {
                return Err(DemError::InvalidLodRange);
            }
        }

        if self.bones.len() > DEM_MAX_BONES {
            return Err(DemError::TooManyBones(self.bones.len() as u8));
        }
        for (bi, b) in self.bones.iter().enumerate() {
            if b.parent < -1 || (b.parent >= 0 && (b.parent as usize) >= bi) {
                return Err(DemError::InvalidBoneParent { bone: bi, parent: b.parent });
            }
            for row in &b.rest_matrix {
                for &v in row {
                    if !v.is_finite() {
                        return Err(DemError::NonFiniteFloat);
                    }
                }
            }
        }

        match &self.vertices {
            DemVertices::Static(vs) => {
                for v in vs {
                    if !v.pos.iter().all(|x| x.is_finite()) {
                        return Err(DemError::NonFiniteFloat);
                    }
                }
            }
            DemVertices::Skinned(vs) => {
                if self.bones.is_empty() && !vs.is_empty() {
                    return Err(DemError::SkinnedWithoutBones);
                }
                for (vi, sv) in vs.iter().enumerate() {
                    if !sv.base.pos.iter().all(|x| x.is_finite()) {
                        return Err(DemError::NonFiniteFloat);
                    }
                    for slot in 0..4 {
                        if sv.weights[slot] > 0 && (sv.joints[slot] as usize) >= self.bones.len() {
                            return Err(DemError::JointOutOfRange {
                                vertex: vi,
                                joint: sv.joints[slot],
                                bone_count: self.bones.len(),
                            });
                        }
                    }
                }
            }
        }

        if self.clips.len() > DEM_MAX_CLIPS {
            return Err(DemError::TooManyClips(self.clips.len() as u8));
        }
        for clip in &self.clips {
            let _ = encode_fixed_ascii::<24>(&clip.name)?;
            if clip.frame_count == 0 || (clip.frame_count as usize) > DEM_MAX_FRAMES_PER_CLIP {
                return Err(DemError::InvalidClipFrameCount(clip.frame_count));
            }
            let expected = (clip.frame_count as usize) * self.bones.len();
            if clip.bone_frames.len() != expected {
                return Err(DemError::InvalidClipFrameCount(clip.frame_count));
            }
            for m in &clip.bone_frames {
                for row in m {
                    for &v in row {
                        if !v.is_finite() {
                            return Err(DemError::NonFiniteFloat);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Serializes `self` into the exact `DEM1` v1 96-byte-header little-endian binary wire format.
    pub fn to_bytes(&self) -> Result<Vec<u8>, DemError> {
        self.validate()?;
        let flags: u16 = if self.vertices.is_skinned() { DEM_FLAG_SKINNED } else { 0 };
        let scale_bytes = encode_fixed_ascii::<32>(&self.scale_id)?;
        let vstride = if self.vertices.is_skinned() { 40 } else { 32 };
        let approx = DEM_HEADER_BYTES
            + self.vertices.len() * vstride
            + self.indices.len() * 2
            + self.bones.len() * 49;
        let mut out = Vec::with_capacity(approx);

        // 96-byte header:
        // 0..4   magic "DEM1"
        // 4..8   version (1 u32)
        // 8..10  flags (u16)
        // 10..12 footprint [u8; 2]
        // 12..44 scale_id [u8; 32]
        // 44..56 aabb_min [f32; 3]
        // 56..68 aabb_max [f32; 3]
        // 68..76 lod0 (first_index u32, index_count u32)
        // 76..84 lod1 (first_index u32, index_count u32)
        // 84..88 vertex_count (u32)
        // 88..92 index_count (u32)
        // 92     bone_count (u8)
        // 93     clip_count (u8)
        // 94..96 reserved (u16 = 0)
        out.extend_from_slice(&DEM_MAGIC);
        out.extend_from_slice(&DEM_VERSION.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&self.footprint);
        out.extend_from_slice(&scale_bytes);
        for &v in &self.aabb_min {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for &v in &self.aabb_max {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.lod0.first_index.to_le_bytes());
        out.extend_from_slice(&self.lod0.index_count.to_le_bytes());
        out.extend_from_slice(&self.lod1.first_index.to_le_bytes());
        out.extend_from_slice(&self.lod1.index_count.to_le_bytes());
        out.extend_from_slice(&(self.vertices.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.indices.len() as u32).to_le_bytes());
        out.push(self.bones.len() as u8);
        out.push(self.clips.len() as u8);
        out.extend_from_slice(&0u16.to_le_bytes());
        debug_assert_eq!(out.len(), DEM_HEADER_BYTES);

        match &self.vertices {
            DemVertices::Static(vs) => {
                for v in vs {
                    write_static_vertex(&mut out, v)?;
                }
            }
            DemVertices::Skinned(vs) => {
                for sv in vs {
                    write_static_vertex(&mut out, &sv.base)?;
                    out.extend_from_slice(&sv.joints);
                    out.extend_from_slice(&sv.weights);
                }
            }
        }

        for &idx in &self.indices {
            out.extend_from_slice(&idx.to_le_bytes());
        }

        for b in &self.bones {
            out.push(b.parent as u8);
            write_mat3x4(&mut out, &b.rest_matrix)?;
        }

        for clip in &self.clips {
            let cname = encode_fixed_ascii::<24>(&clip.name)?;
            out.extend_from_slice(&cname);
            out.extend_from_slice(&clip.frame_count.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            for m in &clip.bone_frames {
                write_mat3x4(&mut out, m)?;
            }
        }

        Ok(out)
    }

    /// Parses and validates a `DEM1` v1 binary buffer field-by-field (no `unsafe` transmutation).
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DemError> {
        let mut r = ByteReader::new(bytes);
        let m = r.take(4)?;
        let magic = [m[0], m[1], m[2], m[3]];
        if magic != DEM_MAGIC {
            return Err(DemError::BadMagic(magic));
        }
        let ver = r.u32()?;
        if ver != DEM_VERSION {
            return Err(DemError::UnsupportedVersion(ver));
        }
        let flags = r.u16()?;
        if (flags & !DEM_FLAG_SKINNED) != 0 {
            return Err(DemError::InvalidFlags(flags));
        }
        let footprint = [r.u8()?, r.u8()?];
        if footprint[0] == 0 || footprint[1] == 0 || footprint[0] > 8 || footprint[1] > 8 {
            return Err(DemError::InvalidFootprint(footprint));
        }
        let scale_id = decode_fixed_ascii(r.take(32)?)?;

        let aabb_min_raw = [r.f32_raw()?, r.f32_raw()?, r.f32_raw()?];
        let aabb_max_raw = [r.f32_raw()?, r.f32_raw()?, r.f32_raw()?];
        for axis in 0..3 {
            if !aabb_min_raw[axis].is_finite()
                || !aabb_max_raw[axis].is_finite()
                || aabb_min_raw[axis] > aabb_max_raw[axis]
            {
                return Err(DemError::InvalidAabb);
            }
        }

        let lod0 = DemLodSubmesh { first_index: r.u32()?, index_count: r.u32()? };
        let lod1 = DemLodSubmesh { first_index: r.u32()?, index_count: r.u32()? };
        let vertex_count = r.u32()?;
        let index_count = r.u32()?;
        let bone_count = r.u8()?;
        let clip_count = r.u8()?;
        let _hdr_reserved = r.u16()?;

        if (vertex_count as usize) > DEM_MAX_VERTS || (vertex_count as usize) > u16::MAX as usize {
            return Err(DemError::TooManyVertices(vertex_count));
        }
        if (index_count as usize) > DEM_MAX_INDICES {
            return Err(DemError::TooManyIndices(index_count));
        }
        if !(index_count as usize).is_multiple_of(3) {
            return Err(DemError::IndicesNotTriangles(index_count as usize));
        }
        if (bone_count as usize) > DEM_MAX_BONES {
            return Err(DemError::TooManyBones(bone_count));
        }
        if (clip_count as usize) > DEM_MAX_CLIPS {
            return Err(DemError::TooManyClips(clip_count));
        }

        let is_skinned = (flags & DEM_FLAG_SKINNED) != 0;
        if is_skinned && bone_count == 0 && vertex_count > 0 {
            return Err(DemError::SkinnedWithoutBones);
        }

        let vertices = if is_skinned {
            let mut vs = Vec::with_capacity(vertex_count as usize);
            for _ in 0..(vertex_count as usize) {
                let base = read_static_vertex(&mut r)?;
                let jb = r.take(4)?;
                let wb = r.take(4)?;
                vs.push(DemSkinnedVertex {
                    base,
                    joints: [jb[0], jb[1], jb[2], jb[3]],
                    weights: [wb[0], wb[1], wb[2], wb[3]],
                });
            }
            DemVertices::Skinned(vs)
        } else {
            let mut vs = Vec::with_capacity(vertex_count as usize);
            for _ in 0..(vertex_count as usize) {
                vs.push(read_static_vertex(&mut r)?);
            }
            DemVertices::Static(vs)
        };

        let mut indices = Vec::with_capacity(index_count as usize);
        for _ in 0..(index_count as usize) {
            indices.push(r.u16()?);
        }

        let mut bones = Vec::with_capacity(bone_count as usize);
        for _ in 0..(bone_count as usize) {
            let parent = r.i8()?;
            let rest_matrix = r.mat3x4()?;
            bones.push(DemBone { parent, rest_matrix });
        }

        let mut clips = Vec::with_capacity(clip_count as usize);
        for _ in 0..(clip_count as usize) {
            let name = decode_fixed_ascii(r.take(24)?)?;
            let frame_count = r.u16()?;
            let _clip_pad = r.u16()?;
            if frame_count == 0 || (frame_count as usize) > DEM_MAX_FRAMES_PER_CLIP {
                return Err(DemError::InvalidClipFrameCount(frame_count));
            }
            let total_mats = (frame_count as usize) * (bone_count as usize);
            let mut bone_frames = Vec::with_capacity(total_mats);
            for _ in 0..total_mats {
                bone_frames.push(r.mat3x4()?);
            }
            clips.push(DemAnimClip { name, frame_count, bone_frames });
        }

        if r.pos != bytes.len() {
            return Err(DemError::TrailingBytes(bytes.len() - r.pos));
        }

        let model = Self {
            scale_id,
            footprint,
            aabb_min: aabb_min_raw,
            aabb_max: aabb_max_raw,
            vertices,
            indices,
            lod0,
            lod1,
            bones,
            clips,
        };
        model.validate()?;
        Ok(model)
    }

    /// Evaluates a `24 Hz` animation clip at `time_sec`, returning one `3x4` affine matrix per bone.
    /// Falls back to each bone's `rest_matrix` if `clip_idx` is out of range or `time_sec` is non-finite.
    pub fn evaluate_clip_palette(&self, clip_idx: usize, time_sec: f32, looping: bool) -> Vec<[[f32; 4]; 3]> {
        let nb = self.bones.len();
        if nb == 0 {
            return Vec::new();
        }
        let Some(clip) = self.clips.get(clip_idx) else {
            return self.bones.iter().map(|b| b.rest_matrix).collect();
        };
        let nf = clip.frame_count as usize;
        if nf == 0 || clip.bone_frames.len() < nf * nb || !time_sec.is_finite() {
            return self.bones.iter().map(|b| b.rest_matrix).collect();
        }
        if nf == 1 {
            return clip.bone_frames[0..nb].to_vec();
        }

        let t_frames = time_sec.max(0.0) * DEM_ANIM_HZ;
        let (f0, f1, alpha) = if looping {
            let wrapped = t_frames.rem_euclid(nf as f32);
            let i0 = (wrapped.floor() as usize) % nf;
            let i1 = (i0 + 1) % nf;
            (i0, i1, wrapped.fract())
        } else {
            let max_f = (nf - 1) as f32;
            let clamped = t_frames.clamp(0.0, max_f);
            let i0 = (clamped.floor() as usize).min(nf - 1);
            let i1 = (i0 + 1).min(nf - 1);
            (i0, i1, clamped - i0 as f32)
        };

        let mut out = Vec::with_capacity(nb);
        for bi in 0..nb {
            let m0 = &clip.bone_frames[f0 * nb + bi];
            let m1 = &clip.bone_frames[f1 * nb + bi];
            let mut blended = [[0.0f32; 4]; 3];
            for r in 0..3 {
                for c in 0..4 {
                    blended[r][c] = m0[r][c] + (m1[r][c] - m0[r][c]) * alpha;
                }
            }
            out.push(blended);
        }
        out
    }

    /// Transforms static or 4-weight CPU-skinned geometry and appends lit (and optional emissive)
    /// triangles into `gfx::Geo`, strictly enforcing `DEM_MAX_VERTS = 60,000`.
    #[allow(clippy::too_many_arguments)]
    pub fn emit_to_geo(
        &self,
        use_lod1: bool,
        world_origin: Vec3,
        yaw: f32,
        scale: f32,
        tint: Color,
        pose: Option<&[[[f32; 4]; 3]]>,
        lit_out: &mut crate::gfx::Geo,
        glow_out: &mut crate::gfx::Geo,
    ) -> Result<usize, DemError> {
        if !world_origin.is_finite() || !yaw.is_finite() || !scale.is_finite() || scale <= 0.0 {
            return Err(DemError::NonFiniteFloat);
        }
        let sub = if use_lod1 { self.lod1 } else { self.lod0 };
        let start = sub.first_index as usize;
        let count = sub.index_count as usize;
        if !count.is_multiple_of(3) {
            return Err(DemError::InvalidLodRange);
        }
        let end = start.checked_add(count).ok_or(DemError::InvalidLodRange)?;
        if end > self.indices.len() {
            return Err(DemError::InvalidLodRange);
        }
        if count == 0 {
            return Ok(0);
        }

        let vtotal = self.vertices.len();
        let slice = &self.indices[start..end];

        let mut lit_remap = vec![u16::MAX; vtotal];
        let mut unique_lit: Vec<usize> = Vec::new();
        for &idx in slice {
            let vi = idx as usize;
            if vi >= vtotal {
                return Err(DemError::IndexOutOfRange { index: idx, vertex_count: vtotal });
            }
            if lit_remap[vi] == u16::MAX {
                lit_remap[vi] = unique_lit.len() as u16;
                unique_lit.push(vi);
            }
        }

        if lit_out.v.len() + unique_lit.len() > DEM_MAX_VERTS {
            return Err(DemError::VertexBufferOverflow {
                current: lit_out.v.len(),
                added: unique_lit.len(),
                max: DEM_MAX_VERTS,
            });
        }

        let vertex_emissive_gain = |vi: usize| -> u16 {
            match &self.vertices {
                DemVertices::Static(v) => v[vi].emissive_gain_u16,
                DemVertices::Skinned(v) => v[vi].base.emissive_gain_u16,
            }
        };

        let mut glow_remap = vec![u16::MAX; vtotal];
        let mut unique_glow: Vec<usize> = Vec::new();
        for tri in slice.as_chunks::<3>().0 {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            if vertex_emissive_gain(i0) > 0
                || vertex_emissive_gain(i1) > 0
                || vertex_emissive_gain(i2) > 0
            {
                for vi in [i0, i1, i2] {
                    if glow_remap[vi] == u16::MAX {
                        glow_remap[vi] = unique_glow.len() as u16;
                        unique_glow.push(vi);
                    }
                }
            }
        }

        if !unique_glow.is_empty() && glow_out.v.len() + unique_glow.len() > DEM_MAX_VERTS {
            return Err(DemError::VertexBufferOverflow {
                current: glow_out.v.len(),
                added: unique_glow.len(),
                max: DEM_MAX_VERTS,
            });
        }

        let (sy, cy) = yaw.sin_cos();
        let transform_vertex = |vi: usize| -> Result<(Vec3, Vec3, &DemStaticVertex), DemError> {
            let (base, mut local_p, mut local_n) = match &self.vertices {
                DemVertices::Static(verts) => {
                    let b = &verts[vi];
                    (b, Vec3::from(b.pos), decode_normal(b.normal_i8))
                }
                DemVertices::Skinned(verts) => {
                    let sv = &verts[vi];
                    let b = &sv.base;
                    let p0 = Vec3::from(b.pos);
                    let n0 = decode_normal(b.normal_i8);
                    if let Some(pal) = pose {
                        if !pal.is_empty() {
                            let mut acc_p = Vec3::ZERO;
                            let mut acc_n = Vec3::ZERO;
                            let mut w_sum = 0.0f32;
                            for slot in 0..4 {
                                let w_u8 = sv.weights[slot];
                                if w_u8 == 0 {
                                    continue;
                                }
                                let j = sv.joints[slot] as usize;
                                if j >= pal.len() {
                                    return Err(DemError::JointOutOfRange {
                                        vertex: vi,
                                        joint: sv.joints[slot],
                                        bone_count: pal.len(),
                                    });
                                }
                                let w = w_u8 as f32 / 255.0;
                                w_sum += w;
                                let m = &pal[j];
                                let tp = vec3(
                                    m[0][0] * p0.x + m[0][1] * p0.y + m[0][2] * p0.z + m[0][3],
                                    m[1][0] * p0.x + m[1][1] * p0.y + m[1][2] * p0.z + m[1][3],
                                    m[2][0] * p0.x + m[2][1] * p0.y + m[2][2] * p0.z + m[2][3],
                                );
                                let tn = vec3(
                                    m[0][0] * n0.x + m[0][1] * n0.y + m[0][2] * n0.z,
                                    m[1][0] * n0.x + m[1][1] * n0.y + m[1][2] * n0.z,
                                    m[2][0] * n0.x + m[2][1] * n0.y + m[2][2] * n0.z,
                                );
                                acc_p += tp * w;
                                acc_n += tn * w;
                            }
                            if w_sum > 1e-6 {
                                let inv = 1.0 / w_sum;
                                (b, acc_p * inv, (acc_n * inv).normalize_or_zero())
                            } else {
                                (b, p0, n0)
                            }
                        } else {
                            (b, p0, n0)
                        }
                    } else {
                        (b, p0, n0)
                    }
                }
            };

            local_p *= scale;
            let world_p = vec3(
                local_p.x * cy + local_p.z * sy + world_origin.x,
                local_p.y + world_origin.y,
                -local_p.x * sy + local_p.z * cy + world_origin.z,
            );
            if local_n.length_squared() <= 1e-12 {
                local_n = Vec3::Y;
            }
            let world_n = vec3(
                local_n.x * cy + local_n.z * sy,
                local_n.y,
                -local_n.x * sy + local_n.z * cy,
            )
            .normalize_or_zero();

            Ok((world_p, world_n, base))
        };

        let mut transformed = vec![(Vec3::ZERO, Vec3::Y); vtotal];
        for &vi in &unique_lit {
            let (wp, wn, _) = transform_vertex(vi)?;
            transformed[vi] = (wp, wn);
        }

        let lit_base = lit_out.v.len() as u16;
        for &vi in &unique_lit {
            let (wp, wn) = transformed[vi];
            let base = match &self.vertices {
                DemVertices::Static(v) => &v[vi],
                DemVertices::Skinned(v) => &v[vi].base,
            };
            let apply_tint = (base.tint_mask & 0x00FF) != 0;
            let (tr, tg, tb) = if apply_tint {
                (tint.r.clamp(0.0, 1.0), tint.g.clamp(0.0, 1.0), tint.b.clamp(0.0, 1.0))
            } else {
                (1.0, 1.0, 1.0)
            };
            let cr = ((base.color_rgba[0] as f32 * tr).round().clamp(0.0, 255.0)) as u8;
            let cg = ((base.color_rgba[1] as f32 * tg).round().clamp(0.0, 255.0)) as u8;
            let cb = ((base.color_rgba[2] as f32 * tb).round().clamp(0.0, 255.0)) as u8;
            let mat_f = (base.mat.min(7)) as f32;
            lit_out.v.push(Vertex {
                position: wp,
                uv: decode_uv(base.uv),
                color: [cr, cg, cb, base.ao],
                normal: vec4(wn.x, wn.y, wn.z, mat_f),
            });
        }

        for &idx in slice {
            lit_out.i.push(lit_base + lit_remap[idx as usize]);
        }

        if !unique_glow.is_empty() {
            let glow_base = glow_out.v.len() as u16;
            for &vi in &unique_glow {
                let (wp, wn) = transformed[vi];
                let base = match &self.vertices {
                    DemVertices::Static(v) => &v[vi],
                    DemVertices::Skinned(v) => &v[vi].base,
                };
                let gain = (base.emissive_gain_u16 as f32 / 256.0).max(0.0);
                let gr = ((base.color_rgba[0] as f32 * gain).round().clamp(0.0, 255.0)) as u8;
                let gg = ((base.color_rgba[1] as f32 * gain).round().clamp(0.0, 255.0)) as u8;
                let gb = ((base.color_rgba[2] as f32 * gain).round().clamp(0.0, 255.0)) as u8;
                glow_out.v.push(Vertex {
                    position: wp,
                    uv: decode_uv(base.uv),
                    color: [gr, gg, gb, 255],
                    normal: vec4(wn.x, wn.y, wn.z, crate::gfx::mat::EMISSIVE),
                });
            }
            for tri in slice.as_chunks::<3>().0 {
                let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                if vertex_emissive_gain(i0) > 0
                    || vertex_emissive_gain(i1) > 0
                    || vertex_emissive_gain(i2) > 0
                {
                    glow_out.i.extend_from_slice(&[
                        glow_base + glow_remap[i0],
                        glow_base + glow_remap[i1],
                        glow_base + glow_remap[i2],
                    ]);
                }
            }
        }

        Ok(count / 3)
    }

    /// Validates `self.scale_id`, `self.footprint`, and `self.aabb_min/aabb_max` against
    /// `source_assets/scale/scale_sheet.json` (`anchor.square_m == 2.0`).
    pub fn validate_against_scale_sheet(&self, scale_sheet_json: &str, tolerance_ratio: f32) -> Result<(), String> {
        let root: serde_json::Value = serde_json::from_str(scale_sheet_json)
            .map_err(|e| format!("invalid scale_sheet.json: {}", e))?;
        let sq_m = root
            .get("anchor")
            .and_then(|a| a.get("square_m"))
            .and_then(|v| v.as_f64())
            .ok_or_else(|| "missing anchor.square_m in scale_sheet.json".to_string())? as f32;
        if (sq_m - crate::tactical::TILE).abs() > 1e-3 {
            return Err(format!(
                "scale_sheet.json square_m {} != tactical::TILE {}",
                sq_m,
                crate::tactical::TILE
            ));
        }

        let entry = root
            .get("things")
            .and_then(|t| t.get(&self.scale_id))
            .or_else(|| root.get("creatures").and_then(|t| t.get(&self.scale_id)))
            .or_else(|| root.get("props").and_then(|t| t.get(&self.scale_id)))
            .or_else(|| root.get("humans").and_then(|t| t.get(&self.scale_id)))
            .ok_or_else(|| format!("scale_id '{}' not found in scale_sheet.json", self.scale_id))?;

        if let Some(fp_arr) = entry.get("footprint").and_then(|f| f.as_array()) {
            if fp_arr.len() == 2 {
                let exp = [
                    fp_arr[0].as_u64().unwrap_or(0) as u8,
                    fp_arr[1].as_u64().unwrap_or(0) as u8,
                ];
                let ok_primary = self.footprint == exp || self.footprint == [exp[1], exp[0]];
                let ok_head_out = entry
                    .get("footprint_head_out")
                    .and_then(|f| f.as_array())
                    .filter(|a| a.len() == 2)
                    .map(|a| {
                        let ho = [a[0].as_u64().unwrap_or(0) as u8, a[1].as_u64().unwrap_or(0) as u8];
                        self.footprint == ho
                    })
                    .unwrap_or(false);
                if !ok_primary && !ok_head_out {
                    return Err(format!(
                        "scale_id '{}' footprint {:?} does not match scale_sheet {:?}",
                        self.scale_id, self.footprint, exp
                    ));
                }
            }
        }

        let tol = tolerance_ratio.max(0.01);
        let aabb_h = self.aabb_max[1] - self.aabb_min[1];
        let aabb_w = self.aabb_max[0] - self.aabb_min[0];
        let aabb_d = self.aabb_max[2] - self.aabb_min[2];

        let check_dim = |label: &str, actual: f32, expected: f32| -> Result<(), String> {
            let diff = (actual - expected).abs();
            if diff <= expected.abs() * tol + 0.02 {
                Ok(())
            } else {
                Err(format!(
                    "scale_id '{}' {} {:.3} m outside {:.0}% of expected {:.3} m",
                    self.scale_id,
                    label,
                    actual,
                    tol * 100.0,
                    expected
                ))
            }
        };

        if let Some(exp_h) = entry
            .get("height_m")
            .or_else(|| entry.get("diameter_m"))
            .or_else(|| entry.get("closed_size_m"))
            .or_else(|| entry.get("closed_diameter_m"))
            .and_then(|v| v.as_f64())
        {
            check_dim("height_m", aabb_h, exp_h as f32)?;
        } else if let Some(sizes) = entry.get("sizes_m").and_then(|v| v.as_array()) {
            let allowed: Vec<f32> = sizes.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            if !allowed.is_empty() && !allowed.iter().any(|&s| (aabb_h - s).abs() <= s * tol + 0.02) {
                return Err(format!(
                    "scale_id '{}' height {:.3} m does not match any of sizes_m {:?}",
                    self.scale_id, aabb_h, allowed
                ));
            }
        }

        if let Some(exp_w) = entry.get("width_m").or_else(|| entry.get("span_m")).and_then(|v| v.as_f64()) {
            check_dim("width_m", aabb_w, exp_w as f32)?;
        }
        if let Some(exp_d) = entry.get("depth_m").and_then(|v| v.as_f64()) {
            check_dim("depth_m", aabb_d, exp_d as f32)?;
        }

        Ok(())
    }

    /// Validates skinned vertex integrity, bone DAG ordering, and finite 3x4 animation frames.
    pub fn validate_skinning_weights(&self) -> Result<(), String> {
        if self.bones.len() > DEM_MAX_BONES {
            return Err(format!(
                "bone count {} exceeds DEM_MAX_BONES ({DEM_MAX_BONES})",
                self.bones.len()
            ));
        }
        for (idx, bone) in self.bones.iter().enumerate() {
            let p = i32::from(bone.parent);
            if p < -1 || p >= idx as i32 {
                return Err(format!(
                    "bone {idx} has invalid parent index {p} (expected -1 or < {idx})"
                ));
            }
            if !bone.rest_matrix.iter().flatten().all(|v| v.is_finite()) {
                return Err(format!("bone {idx} rest_matrix contains non-finite float"));
            }
        }
        for (ci, clip) in self.clips.iter().enumerate() {
            for (fi, mat) in clip.bone_frames.iter().enumerate() {
                if !mat.iter().flatten().all(|v| v.is_finite()) {
                    return Err(format!(
                        "clip {ci} ('{}') bone_frame {fi} contains non-finite float",
                        clip.name
                    ));
                }
            }
        }
        if let DemVertices::Skinned(verts) = &self.vertices {
            let bone_count = self.bones.len();
            if bone_count == 0 {
                return Err("skinned model has 0 bones".to_string());
            }
            for (vi, sv) in verts.iter().enumerate() {
                if !sv.base.pos.iter().all(|c| c.is_finite()) {
                    return Err(format!("skinned vertex {vi} has non-finite position"));
                }
                let mut sum: u16 = 0;
                for lane in 0..4 {
                    let w = sv.weights[lane];
                    let j = usize::from(sv.joints[lane]);
                    if w > 0 && j >= bone_count {
                        return Err(format!(
                            "skinned vertex {vi} lane {lane} references bone {j} >= bone_count {bone_count}"
                        ));
                    }
                    sum += u16::from(w);
                }
                if !(252..=256).contains(&sum) {
                    return Err(format!(
                        "skinned vertex {vi} weight sum {sum} outside allowed range 252..=256"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Validates `self.footprint` against `self.aabb_min` / `self.aabb_max` on the `2.0 m`
    /// tactical square grid, `DEM_MAX_VERTS` (`60,000`), and `LOD1 <= LOD0` triangle budget.
    pub fn validate_two_metre_footprint(&self, max_overhang_m: f32) -> Result<(), String> {
        let [w, d] = self.footprint;
        if w == 0 || d == 0 {
            return Err(format!(
                "footprint [{w}, {d}] must have both dimensions >= 1"
            ));
        }
        if !max_overhang_m.is_finite() || max_overhang_m < 0.0 {
            return Err(format!("invalid max_overhang_m: {max_overhang_m}"));
        }
        for axis in 0..3 {
            if !self.aabb_min[axis].is_finite()
                || !self.aabb_max[axis].is_finite()
                || self.aabb_min[axis] > self.aabb_max[axis]
            {
                return Err(format!("invalid AABB along axis {axis}"));
            }
        }
        if !crate::breakable::aabb_fits_footprint_2m(
            self.aabb_min,
            self.aabb_max,
            w,
            d,
            max_overhang_m,
        ) {
            return Err(format!(
                "AABB {:?}..{:?} exceeds {w}x{d} 2.0m footprint + {max_overhang_m:.3}m overhang",
                self.aabb_min, self.aabb_max
            ));
        }
        if self.vertices.len() > DEM_MAX_VERTS {
            return Err(format!(
                "vertex count {} exceeds DEM_MAX_VERTS ({DEM_MAX_VERTS})",
                self.vertices.len()
            ));
        }
        if self.lod1.index_count > 0 && self.lod1.index_count > self.lod0.index_count {
            return Err(format!(
                "LOD1 index_count ({}) exceeds LOD0 index_count ({})",
                self.lod1.index_count, self.lod0.index_count
            ));
        }
        Ok(())
    }
}

/// Validates a 3-state breakable `DEM1` asset trio (`Intact -> Damaged -> Destroyed`).
pub fn validate_breakable_trio(
    intact: &DemModel,
    damaged: &DemModel,
    destroyed: &DemModel,
) -> Result<(), String> {
    intact.validate_two_metre_footprint(0.25)?;
    damaged.validate_two_metre_footprint(0.25)?;
    destroyed.validate_two_metre_footprint(0.35)?;
    if intact.footprint != damaged.footprint || intact.footprint != destroyed.footprint {
        return Err(format!(
            "breakable trio footprints mismatch: intact={:?}, damaged={:?}, destroyed={:?}",
            intact.footprint, damaged.footprint, destroyed.footprint
        ));
    }
    let h_intact = intact.aabb_max[1] - intact.aabb_min[1];
    let h_damaged = damaged.aabb_max[1] - damaged.aabb_min[1];
    let h_destroyed = destroyed.aabb_max[1] - destroyed.aabb_min[1];
    if h_damaged > h_intact + 0.05 || h_destroyed > h_damaged + 0.05 {
        return Err(format!(
            "breakable trio heights must be non-increasing (intact={h_intact:.3}, damaged={h_damaged:.3}, destroyed={h_destroyed:.3})"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    const IDENTITY_3X4: [[f32; 4]; 3] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];

    fn sample_static_quad() -> DemModel {
        let n = quantize_normal(Vec3::Z, 1);
        let mk_v = |x: f32, y: f32, z: f32, u: f32, v: f32| DemStaticVertex {
            pos: [x, y, z],
            normal_i8: n,
            uv: quantize_uv(vec2(u, v)),
            ao: 240,
            mat: 2,
            tint_mask: 0x0001,
            color_rgba: [200, 180, 160, 255],
            emissive_gain_u16: 0,
            reserved: 0,
        };
        DemModel {
            scale_id: "soldier".to_string(),
            footprint: [1, 1],
            aabb_min: [-0.35, 0.0, -0.225],
            aabb_max: [0.35, 1.80, 0.225],
            vertices: DemVertices::Static(vec![
                mk_v(-0.35, 0.0, -0.225, 0.0, 0.0),
                mk_v(0.35, 0.0, -0.225, 1.0, 0.0),
                mk_v(0.35, 1.80, 0.225, 1.0, 1.0),
                mk_v(-0.35, 1.80, 0.225, 0.0, 1.0),
            ]),
            indices: vec![0, 1, 2, 0, 2, 3, 0, 1, 2],
            lod0: DemLodSubmesh { first_index: 0, index_count: 6 },
            lod1: DemLodSubmesh { first_index: 6, index_count: 3 },
            bones: Vec::new(),
            clips: Vec::new(),
        }
    }

    fn sample_skinned_two_bone() -> DemModel {
        let n = quantize_normal(Vec3::Y, 1);
        let mk_sv = |x: f32, y: f32, z: f32, joints: [u8; 4], weights: [u8; 4], glow: u16| DemSkinnedVertex {
            base: DemStaticVertex {
                pos: [x, y, z],
                normal_i8: n,
                uv: quantize_uv(vec2(0.5, 0.5)),
                ao: 255,
                mat: 1,
                tint_mask: 0x0001,
                color_rgba: [180, 230, 60, 255],
                emissive_gain_u16: glow,
                reserved: 0,
            },
            joints,
            weights,
        };

        let mut moved = IDENTITY_3X4;
        moved[0][3] = 2.0; // +2.0 m along X on frame 1
        moved[1][3] = 1.0; // +1.0 m along Y on frame 1

        DemModel {
            scale_id: "tender".to_string(),
            footprint: [1, 1],
            aabb_min: [-0.30, 0.0, -0.30],
            aabb_max: [0.30, 1.10, 0.30],
            vertices: DemVertices::Skinned(vec![
                mk_sv(-0.30, 0.0, -0.30, [0, 0, 0, 0], [255, 0, 0, 0], 0),
                mk_sv(0.30, 0.0, -0.30, [0, 1, 0, 0], [128, 127, 0, 0], 0),
                mk_sv(0.0, 1.10, 0.30, [1, 0, 0, 0], [255, 0, 0, 0], 512),
            ]),
            indices: vec![0, 1, 2],
            lod0: DemLodSubmesh { first_index: 0, index_count: 3 },
            lod1: DemLodSubmesh { first_index: 0, index_count: 3 },
            bones: vec![
                DemBone { parent: -1, rest_matrix: IDENTITY_3X4 },
                DemBone { parent: 0, rest_matrix: IDENTITY_3X4 },
            ],
            clips: vec![DemAnimClip {
                name: "idle".to_string(),
                frame_count: 2,
                bone_frames: vec![
                    IDENTITY_3X4,
                    IDENTITY_3X4, // frame 0: bone 0, bone 1
                    IDENTITY_3X4,
                    moved, // frame 1: bone 0, bone 1
                ],
            }],
        }
    }

    #[test]
    fn vertex_struct_byte_sizes_and_normal_uv_quantization_roundtrip() {
        assert_eq!(std::mem::size_of::<DemStaticVertex>(), 32);
        assert_eq!(std::mem::size_of::<DemSkinnedVertex>(), 40);

        let dir = vec3(0.36, 0.80, -0.48).normalize();
        let qn = quantize_normal(dir, -1);
        assert_eq!(qn[3], -1);
        let dn = decode_normal(qn);
        assert!((dn - dir).length() < 0.02, "quantized normal drifted: {:?}", dn);

        let uv = vec2(0.25, 0.875);
        let quv = quantize_uv(uv);
        let duv = decode_uv(quv);
        assert!((duv - uv).length() < 1e-4);
    }

    #[test]
    fn static_and_skinned_dem_binary_roundtrip_preserves_all_fields() {
        let s = sample_static_quad();
        let sb = s.to_bytes().expect("serialize static .dem");
        assert_eq!(&sb[0..4], b"DEM1");
        let s_back = DemModel::from_bytes(&sb).expect("parse static .dem");
        assert_eq!(s_back, s);

        let sk = sample_skinned_two_bone();
        let skb = sk.to_bytes().expect("serialize skinned .dem");
        let sk_back = DemModel::from_bytes(&skb).expect("parse skinned .dem");
        assert_eq!(sk_back, sk);
    }

    #[test]
    fn adversarial_binary_inputs_are_rejected_cleanly() {
        let valid = sample_skinned_two_bone().to_bytes().expect("valid bytes");

        // 1. Bad magic
        let mut bad_magic = valid.clone();
        bad_magic[0..4].copy_from_slice(b"GLTF");
        assert_eq!(DemModel::from_bytes(&bad_magic), Err(DemError::BadMagic(*b"GLTF")));

        // 2. Bad version
        let mut bad_ver = valid.clone();
        bad_ver[4..8].copy_from_slice(&99u32.to_le_bytes());
        assert_eq!(DemModel::from_bytes(&bad_ver), Err(DemError::UnsupportedVersion(99)));

        // 3. Truncated bytes
        assert_eq!(DemModel::from_bytes(&valid[..40]), Err(DemError::UnexpectedEof));
        assert_eq!(DemModel::from_bytes(&valid[..valid.len() - 5]), Err(DemError::UnexpectedEof));

        // 4. > 60,000 vertices
        let mut too_many_verts = valid.clone();
        too_many_verts[84..88].copy_from_slice(&60_001u32.to_le_bytes());
        assert_eq!(DemModel::from_bytes(&too_many_verts), Err(DemError::TooManyVertices(60_001)));

        // 5. Out-of-range triangle index
        let mut bad_idx_model = sample_static_quad();
        bad_idx_model.indices[2] = 9;
        assert_eq!(
            bad_idx_model.validate(),
            Err(DemError::IndexOutOfRange { index: 9, vertex_count: 4 })
        );

        // 6. > 48 bones
        let mut too_many_bones = valid.clone();
        too_many_bones[92] = 49;
        assert_eq!(DemModel::from_bytes(&too_many_bones), Err(DemError::TooManyBones(49)));

        // 7. Out-of-range joint index
        let mut bad_joint = sample_skinned_two_bone();
        if let DemVertices::Skinned(ref mut vs) = bad_joint.vertices {
            vs[1].joints[1] = 2; // bone_count is 2 -> valid indices 0..=1
        }
        assert_eq!(
            bad_joint.validate(),
            Err(DemError::JointOutOfRange { vertex: 1, joint: 2, bone_count: 2 })
        );

        // 8. Non-finite AABB
        let mut nan_aabb = valid.clone();
        nan_aabb[44..48].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(DemModel::from_bytes(&nan_aabb), Err(DemError::InvalidAabb));

        // 9. Non-finite or non-positive transform inputs to emit_to_geo
        let quad = sample_static_quad();
        let mut lit = crate::gfx::Geo::new();
        let mut glow = crate::gfx::Geo::new();
        assert_eq!(
            quad.emit_to_geo(false, Vec3::NAN, 0.0, 1.0, WHITE, None, &mut lit, &mut glow),
            Err(DemError::NonFiniteFloat)
        );
        assert_eq!(
            quad.emit_to_geo(false, Vec3::ZERO, f32::INFINITY, 1.0, WHITE, None, &mut lit, &mut glow),
            Err(DemError::NonFiniteFloat)
        );
        assert_eq!(
            quad.emit_to_geo(false, Vec3::ZERO, 0.0, 0.0, WHITE, None, &mut lit, &mut glow),
        Err(DemError::NonFiniteFloat)
        );
        assert_eq!(
            quad.emit_to_geo(false, Vec3::ZERO, 0.0, -1.0, WHITE, None, &mut lit, &mut glow),
            Err(DemError::NonFiniteFloat)
        );
        assert!(lit.v.is_empty() && glow.v.is_empty());
    }

    #[test]
    fn clip_palette_24hz_interpolation_skinning_and_geo_60k_overflow_guard() {
        let model = sample_skinned_two_bone();
        // Halfway between frame 0 (t=0) and frame 1 (t=1/24s) -> alpha = 0.5 -> bone 1 tx=1.0, ty=0.5.
        let pal = model.evaluate_clip_palette(0, 0.5 / DEM_ANIM_HZ, false);
        assert_eq!(pal.len(), 2);
        assert!((pal[1][0][3] - 1.0).abs() < 1e-5);
        assert!((pal[1][1][3] - 0.5).abs() < 1e-5);

        let texels = pack_palette_rgba32f(&pal);
        assert_eq!(texels.len(), 6);

        let mut lit = crate::gfx::Geo::new();
        let mut glow = crate::gfx::Geo::new();
        let tris = model
            .emit_to_geo(
                false,
                vec3(10.0, 0.0, -4.0),
                0.0,
                1.0,
                Color::new(0.5, 1.0, 1.0, 1.0),
                Some(&pal),
                &mut lit,
                &mut glow,
            )
            .expect("emit_to_geo succeeds");
        assert_eq!(tris, 1);
        assert_eq!(lit.v.len(), 3);
        assert_eq!(lit.i.len(), 3);
        assert!((lit.v[2].position.x - 11.0).abs() < 1e-4);
        assert!((lit.v[2].position.y - 1.60).abs() < 1e-4);
        assert_eq!(glow.v.len(), 3);
        assert_eq!(glow.i.len(), 3);
        assert!((glow.v[2].normal.w - crate::gfx::mat::EMISSIVE).abs() < 1e-6);

        lit.v.resize(
            DEM_MAX_VERTS - 2,
            Vertex {
                position: Vec3::ZERO,
                uv: Vec2::ZERO,
                color: [255, 255, 255, 255],
                normal: vec4(0.0, 1.0, 0.0, 0.0),
            },
        );
        let err = model.emit_to_geo(false, Vec3::ZERO, 0.0, 1.0, WHITE, Some(&pal), &mut lit, &mut glow);
        assert_eq!(
            err,
            Err(DemError::VertexBufferOverflow {
                current: DEM_MAX_VERTS - 2,
                added: 3,
                max: DEM_MAX_VERTS,
            })
        );
    }

    #[test]
    fn scale_sheet_validator_checks_real_scale_sheet_json() {
        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/source_assets/scale/scale_sheet.json"
        ))
        .expect("read scale_sheet.json");

        let soldier = sample_static_quad();
        soldier
            .validate_against_scale_sheet(&json, 0.05)
            .expect("1.80 m soldier matches scale_sheet.json");

        let tender = sample_skinned_two_bone();
        tender
            .validate_against_scale_sheet(&json, 0.05)
            .expect("1.10 m tender matches scale_sheet.json");

        let mut wrong_height = soldier.clone();
        wrong_height.aabb_max[1] = 2.60;
        assert!(wrong_height.validate_against_scale_sheet(&json, 0.05).is_err());

        let mut wrong_fp = soldier.clone();
        wrong_fp.footprint = [2, 2];
        assert!(wrong_fp.validate_against_scale_sheet(&json, 0.05).is_err());

        let mut unknown = soldier;
        unknown.scale_id = "nonexistent_unit".to_string();
        assert!(unknown.validate_against_scale_sheet(&json, 0.05).is_err());
    }

    #[test]
    fn python_export_dem_fixtures_roundtrip_and_emit_in_rust() {
        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/source_assets/scale/scale_sheet.json"
        ))
        .expect("read scale_sheet.json");
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/source_assets/blender/export_dem.py");
        let pid = std::process::id();
        let static_path = format!("/tmp/de_w6_py_static_{}.dem", pid);
        let skinned_path = format!("/tmp/de_w6_py_skinned_{}.dem", pid);

        let st1 = Command::new("python3")
            .args([script, "--write-sample", &static_path])
            .status()
            .expect("run export_dem.py static");
        assert!(st1.success());

        let st2 = Command::new("python3")
            .args([script, "--write-sample", &skinned_path, "--skinned"])
            .status()
            .expect("run export_dem.py skinned");
        assert!(st2.success());

        let static_bytes = std::fs::read(&static_path).expect("read static .dem");
        let skinned_bytes = std::fs::read(&skinned_path).expect("read skinned .dem");
        let _ = std::fs::remove_file(&static_path);
        let _ = std::fs::remove_file(&skinned_path);

        let m_static = DemModel::from_bytes(&static_bytes).expect("Rust parses Python static .dem");
        assert_eq!(m_static.scale_id, "cinder");
        assert_eq!(m_static.lod0.index_count, 36);
        assert_eq!(m_static.lod1.index_count, 18);
        m_static.validate_against_scale_sheet(&json, 0.05).expect("cinder scale valid");

        let m_skinned = DemModel::from_bytes(&skinned_bytes).expect("Rust parses Python skinned .dem");
        assert_eq!(m_skinned.scale_id, "tender");
        assert_eq!(m_skinned.bones.len(), 2);
        assert_eq!(m_skinned.clips.len(), 1);
        assert_eq!(m_skinned.clips[0].name, "idle");
        m_skinned.validate_against_scale_sheet(&json, 0.05).expect("tender scale valid");

        let pose = m_skinned.evaluate_clip_palette(0, 0.1, true);
        let mut lit = crate::gfx::Geo::new();
        let mut glow = crate::gfx::Geo::new();
        let tris_lod0 = m_skinned
            .emit_to_geo(false, Vec3::ZERO, 0.4, 1.0, WHITE, Some(&pose), &mut lit, &mut glow)
            .expect("emit Python skinned LOD0");
        assert_eq!(tris_lod0, 12);
        assert!(!glow.v.is_empty());
    }

    #[test]
    fn validate_skinning_footprint_and_breakable_trio_checks() {
        let mut intact = sample_static_quad();
        intact.footprint = [1, 1];
        intact.aabb_min = [-0.9, 0.0, -0.9];
        intact.aabb_max = [0.9, 2.4, 0.9];
        assert!(intact.validate_two_metre_footprint(0.1).is_ok());

        let mut damaged = intact.clone();
        damaged.aabb_max[1] = 1.4;
        let mut destroyed = intact.clone();
        destroyed.aabb_max[1] = 0.45;
        assert!(validate_breakable_trio(&intact, &damaged, &destroyed).is_ok());

        let mut taller_wreck = destroyed.clone();
        taller_wreck.aabb_max[1] = 2.0;
        assert!(validate_breakable_trio(&intact, &damaged, &taller_wreck).is_err());

        let mut skinned = sample_static_quad();
        skinned.bones = vec![
            DemBone { parent: -1, rest_matrix: IDENTITY_3X4 },
            DemBone { parent: 0, rest_matrix: IDENTITY_3X4 },
        ];
        let base_v = match &skinned.vertices {
            DemVertices::Static(v) => v[0],
            DemVertices::Skinned(v) => v[0].base,
        };
        skinned.vertices = DemVertices::Skinned(vec![DemSkinnedVertex {
            base: base_v,
            joints: [0, 1, 0, 0],
            weights: [200, 55, 0, 0],
        }]);
        assert!(skinned.validate_skinning_weights().is_ok());

        if let DemVertices::Skinned(ref mut vs) = skinned.vertices {
            vs[0].weights = [0, 0, 0, 0];
        }
        assert!(skinned.validate_skinning_weights().is_err());
    }
}

