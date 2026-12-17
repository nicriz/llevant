# Tally fixtures

MCNP output used by the field tests (`llevant-scene/tests/tallies.rs`, the CLI,
viewer and Python tests), copied from
[aci-tallies](https://github.com/Fusion4Energy/aci-tallies)' `tests/fixtures` (v0.1.0),
which reads them and has the full set:

- `pencil_beam_input.mcnp`, `.msht`: a pencil beam through FMESH tallies (`TR=` included),
  every voxel the beam crosses scoring its chord over its volume;
- `mctal/probe`: one ray along +x through slabs and a lattice, so every F4 bin is its
  chord over its volume; `mctal/levels` and `mctal/kcode`: other MCTAL layouts;
- `d1suned/`: D1SUNED cell-under-voxel meshes (`out=cuv`), with their `README.md`.

Each `.m` is the MCTAL file of the input with the same stem.

Not from aci-tallies: `wwinp/cyl.wwout` is the mesh-based weight-window file (WWOUT, read as
a WWINP) that MCNP 6.3 wrote for `wwinp/cyl.mcnp`: a cylindrical `(r, z, θ)` mesh of
3 × 4 × 3 voxels off the origin, neutrons in two energy groups and photons in one.

Not from aci-tallies either: `xdmf/` holds what MCNP 6.3 wrote for `xdmf/pencil_beam_xdmf.mcnp`,
which is `pencil_beam_input.mcnp` with `OUT=XDMF` on every FMESH: the XDMF file
`pencil_beam_xdmf.msht.xdmf` and the runtape `pencil_beam_xdmf.r.h5` (HDF5) it points to, which
holds the values (`/results/mesh_tally`). The same meshes and scores as `pencil_beam_input.msht`.
