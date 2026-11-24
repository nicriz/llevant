//! MCNP mesh-based weight-window files (WWINP, WWOUT, WWONE), as the MCNP
//! 6.3 manual's Appendix A (Table A.1) writes them: for each particle type
//! the lower weight-window bounds on a rectangular `(x, y, z)` or
//! cylindrical `(r, z, θ)` mesh, per energy group and time bin. Spherical
//! meshes (`nwg = 3`) are not read: [`aci_tallies_geom::Geometry`] has no
//! such mesh.
//!
//! Each particle's bounds are a field on the mesh ([`Wwinp::values`]), drawn
//! like an FMESH tally's: the particle as the tally, its energy groups and
//! time bins as the energy and time bins. A bound of 0 (no weight-window
//! game in that voxel) or below is no value.

use std::path::Path;

use aci_tallies_geom::Geometry;
use llevant::{Error, Result};

/// A weight-window file, read whole.
#[derive(Clone, Debug)]
pub struct Wwinp {
    /// The problem identification of the run that wrote it (date and time).
    pub probid: String,
    /// The mesh, shared by every particle type.
    pub geometry: Geometry,
    /// The particle types with windows (`ne > 0`), in file order.
    pub particles: Vec<Particle>,
}

/// One particle type's windows.
#[derive(Clone, Debug)]
pub struct Particle {
    /// MCNP's particle number (`ipt`, Table 4.3: 1 neutron, 2 photon...).
    pub number: u32,
    /// Upper time bounds (shakes); empty when the windows don't depend on
    /// time.
    pub time_bounds: Vec<f64>,
    /// Upper energy bounds (MeV), one per group.
    pub energy_bounds: Vec<f64>,
    /// Lower bounds, as the file has them: per time bin, per energy
    /// group, a block of every voxel with x (r) fastest, then y (z), then
    /// z (θ).
    values: Vec<f64>,
}

impl Particle {
    /// Number of energy groups.
    pub fn groups(&self) -> usize {
        self.energy_bounds.len()
    }

    /// Number of time bins (1 when the windows don't depend on time).
    pub fn times(&self) -> usize {
        self.time_bounds.len().max(1)
    }

    /// MCNP's symbol for the particle (`n`, `p`, `h`, `/`).
    pub fn symbol(&self) -> &'static str {
        particle(self.number).0
    }

    /// The particle's name (`neutron`).
    pub fn name(&self) -> &'static str {
        particle(self.number).1
    }
}

/// Symbol and name of MCNP particle number `ipt` (manual Table 4.3).
pub fn particle(ipt: u32) -> (&'static str, &'static str) {
    const P: [(&str, &str); 37] = [
        ("n", "neutron"),
        ("p", "photon"),
        ("e", "electron"),
        ("|", "negative muon"),
        ("q", "anti neutron"),
        ("u", "electron neutrino"),
        ("v", "muon neutrino"),
        ("f", "positron"),
        ("h", "proton"),
        ("l", "lambda baryon"),
        ("+", "positive sigma baryon"),
        ("-", "negative sigma baryon"),
        ("x", "cascade"),
        ("y", "negative cascade"),
        ("o", "omega baryon"),
        ("!", "positive muon"),
        ("<", "anti electron neutrino"),
        (">", "anti muon neutrino"),
        ("g", "anti proton"),
        ("/", "positive pion"),
        ("z", "neutral pion"),
        ("k", "positive kaon"),
        ("%", "kaon, short"),
        ("^", "kaon, long"),
        ("b", "anti lambda baryon"),
        ("_", "anti positive sigma baryon"),
        ("~", "anti negative sigma baryon"),
        ("c", "anti cascade"),
        ("w", "positive cascade"),
        ("@", "anti omega"),
        ("d", "deuteron"),
        ("t", "triton"),
        ("s", "helion"),
        ("a", "alpha"),
        ("*", "negative pion"),
        ("?", "negative kaon"),
        ("#", "heavy ion"),
    ];
    match ipt {
        1..=37 => P[ipt as usize - 1],
        _ => ("?", "particle"),
    }
}

/// Whether `head` (the first bytes of a file) starts like a weight-window
/// file: a first line `if iv ni nr` with `if = 1`, `iv` 1 or 2, `nr` 10 or
/// 16, then lines of `ni` integers (`nt`, if `iv = 2`, and `ne`), then the
/// mesh's numbers.
pub fn is_wwinp(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.lines();
    let Some(first) = lines.next() else {
        return false;
    };
    let ints: Vec<i64> = first
        .split_whitespace()
        .take(4)
        .map_while(|t| t.parse().ok())
        .collect();
    let [file, iv, ni, nr] = ints[..] else {
        return false;
    };
    if file != 1 || !(1..=2).contains(&iv) || !(1..=99).contains(&ni) || !(nr == 10 || nr == 16) {
        return false;
    }
    // nt (if iv = 2) and ne: ni integers each, 7 to a line.
    let want = ni as usize * iv as usize;
    let mut got = 0;
    for l in lines.by_ref() {
        for t in l.split_whitespace() {
            if t.parse::<i64>().map_or(true, |n| n < 0) {
                return false;
            }
            got += 1;
        }
        if got >= want {
            break;
        }
    }
    if got != want {
        return false;
    }
    // nfx nfy nfz x0 y0 z0: six numbers.
    lines
        .next()
        .map(|l| {
            let t: Vec<&str> = l.split_whitespace().collect();
            t.len() == 6 && t.iter().all(|t| number(t).is_some())
        })
        .unwrap_or(false)
}

/// A number as Fortran writes it, also with the `E` left out of a
/// three-digit exponent (`1.2345-100`).
fn number(t: &str) -> Option<f64> {
    if let Ok(x) = t.parse::<f64>() {
        return Some(x);
    }
    let b = t.as_bytes();
    let k = (1..b.len())
        .rev()
        .find(|&k| (b[k] == b'+' || b[k] == b'-') && b[k - 1].is_ascii_digit())?;
    format!("{}E{}", &t[..k], &t[k..]).parse().ok()
}

impl Wwinp {
    /// Read the weight-window file at `path`.
    pub fn read(path: &Path) -> Result<Wwinp> {
        let text = std::fs::read_to_string(path).map_err(|e| Error::Io {
            path: path.to_path_buf(),
            source: e,
        })?;
        Wwinp::parse(&text)
            .map_err(|e| Error::Invalid(format!("{}: weight-window file: {e}", path.display())))
    }

    /// Read a weight-window file's text.
    pub fn parse(text: &str) -> std::result::Result<Wwinp, String> {
        let mut lines = text.lines();
        let first = lines.next().ok_or("empty file")?;
        let head: Vec<&str> = first.split_whitespace().collect();
        if head.len() < 4 {
            return Err("the first line is not `if iv ni nr probid`".into());
        }
        let int = |t: &str| {
            t.parse::<i64>()
                .map_err(|_| format!("`{t}` in the first line is not an integer"))
        };
        let (iv, ni, nr) = (int(head[1])?, int(head[2])?, int(head[3])?);
        if !(1..=2).contains(&iv) {
            return Err(format!("iv = {iv}: 1 or 2"));
        }
        if !(1..=99).contains(&ni) {
            return Err(format!("ni = {ni} particle types"));
        }
        let probid = head[4..].join(" ");

        let mut toks = lines.flat_map(str::split_whitespace).enumerate();
        let mut take = |n: usize, what: &str| -> std::result::Result<Vec<f64>, String> {
            (0..n)
                .map(|_| {
                    let (k, t) = toks
                        .next()
                        .ok_or_else(|| format!("ends before the {what}"))?;
                    number(t).ok_or_else(|| {
                        format!("number {} (`{t}`, in the {what}) unreadable", k + 1)
                    })
                })
                .collect()
        };
        let count = |x: f64, what: &str| -> std::result::Result<usize, String> {
            (x >= 0.0 && x.fract() == 0.0 && x < 1e9)
                .then_some(x as usize)
                .ok_or_else(|| format!("{what} = {x} is not a count"))
        };

        let ni = ni as usize;
        let nt = if iv == 2 {
            take(ni, "time bin counts")?
                .into_iter()
                .map(|x| count(x, "nt"))
                .collect::<std::result::Result<Vec<_>, _>>()?
        } else {
            vec![1; ni]
        };
        let ne = take(ni, "energy group counts")?
            .into_iter()
            .map(|x| count(x, "ne"))
            .collect::<std::result::Result<Vec<_>, _>>()?;

        let a = take(6, "mesh description")?;
        let (nfx, nfy, nfz) = (
            count(a[0], "nfx")?,
            count(a[1], "nfy")?,
            count(a[2], "nfz")?,
        );
        let origin = [a[3], a[4], a[5]];
        let (ncx, ncy, ncz, nwg, axis, vec);
        match nr {
            10 => {
                let b = take(4, "mesh description")?;
                (ncx, ncy, ncz) = (
                    count(b[0], "ncx")?,
                    count(b[1], "ncy")?,
                    count(b[2], "ncz")?,
                );
                nwg = b[3];
                (axis, vec) = ([0.0; 3], [0.0; 3]);
            }
            16 => {
                let b = take(10, "mesh description")?;
                (ncx, ncy, ncz) = (
                    count(b[0], "ncx")?,
                    count(b[1], "ncy")?,
                    count(b[2], "ncz")?,
                );
                axis = [b[3] - origin[0], b[4] - origin[1], b[5] - origin[2]];
                vec = [b[6] - origin[0], b[7] - origin[1], b[8] - origin[2]];
                nwg = b[9];
            }
            _ => return Err(format!("nr = {nr}: 10 or 16")),
        }

        // Coarse meshes: the first bound, then per coarse bin its number of
        // fine bins, its upper bound and the fine mesh ratio (always 1).
        let mut fine =
            |nc: usize, nf: usize, axis: char| -> std::result::Result<Vec<f64>, String> {
                let what = format!("{axis} mesh");
                let c = take(1 + 3 * nc, &what)?;
                let mut bounds = vec![c[0]];
                for t in c[1..].chunks(3) {
                    let (n, hi, ratio) = (
                        count(t[0], &format!("fine bins of a coarse {axis} bin"))?,
                        t[1],
                        t[2],
                    );
                    if n == 0 {
                        return Err(format!("a coarse {axis} bin of no fine bins"));
                    }
                    if (ratio - 1.0).abs() > 1e-9 {
                        return Err(format!("{axis} fine mesh ratio {ratio}: only 1 is read"));
                    }
                    let lo = *bounds.last().expect("a first bound");
                    bounds.extend((1..=n).map(|k| {
                        if k == n {
                            hi
                        } else {
                            lo + (hi - lo) * k as f64 / n as f64
                        }
                    }));
                }
                if bounds.len() != nf + 1 {
                    return Err(format!(
                        "{} fine {axis} bins in the coarse mesh, {nf} in the header",
                        bounds.len() - 1
                    ));
                }
                Ok(bounds)
            };
        let (cx, cy, cz) = match nwg as i64 {
            2 => ('r', 'z', 'θ'),
            _ => ('x', 'y', 'z'),
        };
        let bx = fine(ncx, nfx, cx)?;
        let by = fine(ncy, nfy, cy)?;
        let bz = fine(ncz, nfz, cz)?;
        let geometry = match (nwg as i64, nr) {
            (1, _) => Geometry::Rectangular {
                x_bounds: bx,
                y_bounds: by,
                z_bounds: bz,
                transform: None,
            },
            (2, 16) => Geometry::Cylindrical {
                r_bounds: bx,
                z_bounds: by,
                theta_bounds: bz,
                origin,
                axis,
                vec,
            },
            (3, _) => return Err("spherical (r, φ, θ) meshes are not read".into()),
            (g, _) => return Err(format!("nwg = {g} with nr = {nr}")),
        };
        geometry.validate().map_err(|e| format!("mesh: {e}"))?;

        let nft = nfx * nfy * nfz;
        let mut particles = Vec::new();
        for i in 0..ni {
            if ne[i] == 0 {
                continue;
            }
            let what = format!("particle {} bounds", i + 1);
            let time_bounds = if nt[i] > 1 {
                take(nt[i], &what)?
            } else {
                Vec::new()
            };
            let energy_bounds = take(ne[i], &what)?;
            let values = take(nft * ne[i] * nt[i].max(1), &what)?;
            particles.push(Particle {
                number: i as u32 + 1,
                time_bounds,
                energy_bounds,
                values,
            });
        }
        if let Some((k, t)) = toks.next() {
            return Err(format!("number {} (`{t}`) and on are left over", k + 1));
        }
        if particles.is_empty() {
            return Err("no particle type has windows".into());
        }
        Ok(Wwinp {
            probid,
            geometry,
            particles,
        })
    }

    /// The particle of MCNP number `ipt`, if it has windows.
    pub fn particle(&self, ipt: u32) -> Option<&Particle> {
        self.particles.iter().find(|p| p.number == ipt)
    }

    /// The lower bounds of `p` in energy group `group` and time bin `time`,
    /// per voxel in [`Geometry`]'s flat order; bounds of 0 (no window) and
    /// below are NaN.
    pub fn values(&self, p: &Particle, group: usize, time: usize) -> Vec<f32> {
        let (ni, nj, nk) = self.geometry.dims();
        let nft = ni * nj * nk;
        let block = &p.values[(time * p.groups() + group) * nft..][..nft];
        let mut out = vec![f32::NAN; nft];
        // The file: i (x, r) fastest, then j, then k; the geometry: k fastest.
        for k in 0..nk {
            for j in 0..nj {
                for i in 0..ni {
                    let w = block[i + ni * (j + nj * k)];
                    if w > 0.0 {
                        out[self.geometry.index(i, j, k)] = w as f32;
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rectangular, two particles (neutrons with two groups, photons with
    /// one), the second x coarse bin split in two.
    const REC: &str =
        "         1         1         2        10                     01/01/26 00:00:00
         2         1
   3.0000       1.0000       2.0000      -10.000      -5.0000       0.0000
   2.0000       1.0000       1.0000       1.0000
  -10.000       1.0000       0.0000       1.0000       2.0000       10.000
   1.0000
  -5.0000       1.0000       5.0000       1.0000
   0.0000       2.0000       4.0000       1.0000
   1.0000       100.00
   1.0000       2.0000       3.0000       4.0000       5.0000       6.0000
   0.0000       0.2000       0.3000       0.4000       0.5000       0.6000
   20.000
   7.0000       8.0000       9.0000       1.0000       1.1000       1.2-100
";

    #[test]
    fn rectangular() {
        assert!(is_wwinp(REC.as_bytes()));
        let w = Wwinp::parse(REC).unwrap();
        assert_eq!(w.probid, "01/01/26 00:00:00");
        let Geometry::Rectangular {
            x_bounds,
            y_bounds,
            z_bounds,
            ..
        } = &w.geometry
        else {
            panic!("rectangular")
        };
        assert_eq!(x_bounds, &[-10.0, 0.0, 5.0, 10.0]);
        assert_eq!(y_bounds, &[-5.0, 5.0]);
        assert_eq!(z_bounds, &[0.0, 2.0, 4.0]);
        assert_eq!(w.particles.len(), 2);
        let n = w.particle(1).unwrap();
        assert_eq!((n.groups(), n.times(), n.symbol()), (2, 1, "n"));
        // File order x fastest; the geometry's k (z) fastest.
        let v = w.values(n, 0, 0);
        let at = |i, k| v[w.geometry.index(i, 0, k)];
        assert_eq!([at(0, 0), at(1, 0), at(2, 0)], [1.0, 2.0, 3.0]);
        assert_eq!([at(0, 1), at(1, 1), at(2, 1)], [4.0, 5.0, 6.0]);
        let g1 = w.values(n, 1, 0);
        assert!(g1[w.geometry.index(0, 0, 0)].is_nan(), "0 is no window");
        assert_eq!(g1[w.geometry.index(2, 0, 1)], 0.6);
        let p = w.particle(2).unwrap();
        assert_eq!(p.symbol(), "p");
        let v = w.values(p, 0, 0);
        assert_eq!(p.values[5], 1.2e-100, "1.2-100 is 1.2E-100");
        assert_eq!(
            [v[w.geometry.index(1, 0, 0)], v[w.geometry.index(0, 0, 1)]],
            [8.0, 1.0]
        );
        // A point is in the voxel with its value.
        let k = w.geometry.locate([7.0, 0.0, 3.0]).unwrap();
        assert_eq!(w.values(n, 0, 0)[k], 6.0);
    }

    const CYL: &str =
        "         1         1         1        16                     01/01/26 00:00:00
         1
   2.0000       2.0000       4.0000       1.0000       2.0000      -10.000
   1.0000       1.0000       2.0000       1.0000       2.0000       30.000
   11.000       2.0000      -10.000       2.0000
   0.0000       2.0000       50.000       1.0000
   0.0000       2.0000       40.000       1.0000
   0.0000       2.0000      0.50000       1.0000       2.0000       1.0000
   1.0000
   100.00
   1.0000       2.0000       3.0000       4.0000       5.0000       6.0000
   7.0000       8.0000       9.0000       10.000       11.000       12.000
   13.000       14.000       15.000       16.000
";

    #[test]
    fn cylindrical() {
        assert!(is_wwinp(CYL.as_bytes()));
        let w = Wwinp::parse(CYL).unwrap();
        let Geometry::Cylindrical {
            r_bounds,
            z_bounds,
            theta_bounds,
            origin,
            axis,
            vec,
        } = &w.geometry
        else {
            panic!("cylindrical")
        };
        assert_eq!(r_bounds, &[0.0, 25.0, 50.0]);
        assert_eq!(z_bounds, &[0.0, 20.0, 40.0]);
        assert_eq!(theta_bounds, &[0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(origin, &[1.0, 2.0, -10.0]);
        assert_eq!(axis, &[0.0, 0.0, 40.0], "from the origin to (x1, y1, z1)");
        assert_eq!(vec, &[10.0, 0.0, 0.0], "from the origin to (x2, y2, z2)");
        let n = w.particle(1).unwrap();
        let v = w.values(n, 0, 0);
        // Voxel (r 1, z 0, θ 1): file index 1 + 2*(0 + 2*1) = 5, the 6th value.
        assert_eq!(v[w.geometry.index(1, 0, 1)], 6.0);
        // r = 30 off the axis at θ = 1/4 (along y), 5 cm up: that voxel.
        let k = w.geometry.locate([1.0, 32.0, -5.0]).unwrap();
        assert_eq!(v[k], 6.0);
    }

    #[test]
    fn not_weight_windows() {
        assert!(!is_wwinp(b"cell,dose [Sv/h]\n1,2\n"));
        assert!(!is_wwinp(b"mcnp   version 6     ld=05/08/13\n"));
        assert!(!is_wwinp(b"1 1 1 12\n1\n"));
        assert!(Wwinp::parse(&CYL.replace("13.000       14.000", "13.000")).is_err());
        assert!(Wwinp::parse(&format!("{CYL}  1.0\n")).is_err());
    }
}
