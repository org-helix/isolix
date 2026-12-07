//! World to page: one cell is one world unit, `z` goes up.
//! Isometric: the first axis runs down-right, the second down-left. Top view drops `z`.

/// Page units per cell.
pub const UNIT: f32 = 48.0;
const COS: f32 = 0.866_025_4;
const SIN: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct View {
    pub iso: bool,
}

impl View {
    pub fn project(self, x: f32, y: f32, z: f32) -> [f32; 2] {
        if self.iso {
            [(x - y) * COS * UNIT, ((x + y) * SIN - z) * UNIT]
        } else {
            [x * UNIT, y * UNIT]
        }
    }

    /// The floor point (`z` = 0) under a page point.
    pub fn unproject(self, p: [f32; 2]) -> [f32; 2] {
        if self.iso {
            let a = p[0] / (COS * UNIT);
            let b = p[1] / (SIN * UNIT);
            [(a + b) / 2.0, (b - a) / 2.0]
        } else {
            [p[0] / UNIT, p[1] / UNIT]
        }
    }

    pub fn cell_at(self, p: [f32; 2]) -> [i32; 2] {
        let w = self.unproject(p);
        [w[0].floor() as i32, w[1].floor() as i32]
    }

    /// Page directions of text lying on the floor along the first (or, `turned`, second) axis.
    pub fn text_axes(self, turned: bool) -> ([f32; 2], [f32; 2]) {
        match (self.iso, turned) {
            (true, false) => ([COS, SIN], [-COS, SIN]),
            (true, true) => ([COS, -SIN], [COS, SIN]),
            (false, false) => ([1.0, 0.0], [0.0, 1.0]),
            (false, true) => ([0.0, -1.0], [1.0, 0.0]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unproject_inverts_project_on_the_floor() {
        for iso in [true, false] {
            let v = View { iso };
            let w = v.unproject(v.project(3.25, -2.5, 0.0));
            assert!((w[0] - 3.25).abs() < 1e-4 && (w[1] + 2.5).abs() < 1e-4);
            assert_eq!(v.cell_at(v.project(-0.5, 1.5, 0.0)), [-1, 1]);
        }
    }
}
