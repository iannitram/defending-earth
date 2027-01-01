# MPFB2 CC0 Human Base Mesh and Morph Targets

## Upstream source

* Repository: `https://github.com/makehumancommunity/mpfb2`
* Release tag: `v2.0.18` (`https://github.com/makehumancommunity/mpfb2/archive/refs/tags/v2.0.18.tar.gz`)
* Upstream asset licence: **CC0 1.0 Universal** (`LICENSE.md` and `LICENSE.ASSETS.md`)

Verbatim asset licence statement from upstream `LICENSE.md`:

> "These assets have been released under CC0 1.0 Universal. In summary this means that to the fullest extent possible, it is the intention of the MakeHuman team that anyone can do whatever they want with it."

## What is kept locally (and excluded from git via `.gitignore`)

Only CC0 data files from `src/mpfb/data/` are extracted into `source_assets/mpfb2_cc0/` by `scripts/rebuild_blender_assets.sh`:

* `3dobjs/base.obj` (`19,158` vertices, `18,486` quad faces; `g body` human mesh plus `helper-l-eye` / `helper-r-eye`)
* `targets/` (`1,258` `.target.gz` morph target offset files)
* `mesh_metadata/` (`6` JSON vertex-group and joint metadata tables, including `basemesh_vertex_groups.json`)
* `LICENSE.md`, `LICENSE.ASSETS.md`

**Zero** `.py` files from MPFB2 are copied, imported, or shipped (`find source_assets/mpfb2_cc0 -name '*.py'` is verified equal to `0` by `scripts/rebuild_blender_assets.sh`). All Blender mesh-loading, morphing, shading, clothing, and rigging scripts in `source_assets/blender/soldier/` are this project's own code.
