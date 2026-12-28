// XI2 device events carry coordinates and sparse valuators in the same sample.
use crate::board::Result;
use x11rb::{
    connection::Connection,
    protocol::{
        xinput::{self as xi, ConnectionExt as _},
        xproto::{ConnectionExt as _, Window},
    },
};
#[derive(Default)]
pub struct Pen {
    axes: Vec<Axis>,
}
struct Axis {
    source: u16,
    axis: u16,
    min: f64,
    max: f64,
    last: f32,
}
fn real(v: xi::Fp3232) -> f64 {
    v.integral as f64 + v.frac as f64 / 4294967296.
}
impl Pen {
    pub fn enable(&mut self, c: &impl Connection, win: Window) -> Result<()> {
        let version = c.xinput_xi_query_version(2, 1)?.reply()?;
        if version.major_version < 2 {
            return Err("XInput 2 tidak tersedia".into());
        }
        use xi::XIEventMask as M;
        self.scan(c)?;
        let events = M::BUTTON_PRESS | M::BUTTON_RELEASE | M::MOTION;
        c.xinput_xi_select_events(
            win,
            &[
                xi::EventMask {
                    deviceid: 1,
                    mask: vec![events],
                },
                xi::EventMask {
                    deviceid: 0,
                    mask: vec![M::HIERARCHY],
                },
            ],
        )?
        .check()?;
        Ok(())
    }
    pub fn scan(&mut self, c: &impl Connection) -> Result<()> {
        let label = c.intern_atom(false, b"Abs Pressure")?.reply()?.atom;
        self.axes.clear();
        for dev in c.xinput_xi_query_device(0u16)?.reply()?.infos {
            if dev.type_ != xi::DeviceType::SLAVE_POINTER || !dev.enabled {
                continue;
            }
            for class in dev.classes {
                if let xi::DeviceClassData::Valuator(v) = class.data {
                    if v.label == label && real(v.max) > real(v.min) {
                        self.axes.push(Axis {
                            source: dev.deviceid,
                            axis: v.number,
                            min: real(v.min),
                            max: real(v.max),
                            last: 1.,
                        });
                    }
                }
            }
        }
        Ok(())
    }
    pub fn connected(&self) -> bool {
        !self.axes.is_empty()
    }
    pub fn sample(&mut self, id: u16, mask: &[u32], values: &[xi::Fp3232]) -> f32 {
        let Some(a) = self.axes.iter_mut().find(|a| a.source == id) else {
            return 1.;
        };
        let idx = a.axis as usize;
        let bit = 1u32 << (idx % 32);
        if mask.get(idx / 32).is_some_and(|word| word & bit != 0) {
            let n = mask[..idx / 32].iter().map(|m| m.count_ones()).sum::<u32>()
                + (mask[idx / 32] & (bit - 1)).count_ones();
            if let Some(value) = values.get(n as usize) {
                a.last = ((real(*value) - a.min) / (a.max - a.min)).clamp(0., 1.) as f32
            }
        }
        a.last
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_pressure() {
        let mut p = Pen {
            axes: vec![Axis {
                source: 9,
                axis: 35,
                min: 10.,
                max: 8202.,
                last: 1.,
            }],
        };
        let val = |integral| xi::Fp3232 { integral, frac: 0 };
        assert_eq!(p.sample(9, &[3, 8], &[val(2), val(3), val(4106)]), 0.5);
        assert_eq!(p.sample(9, &[1], &[val(2)]), 0.5);
        assert_eq!(p.sample(4, &[], &[]), 1.);
        assert_eq!(p.sample(9, &[0, 8], &[val(9999)]), 1.);
    }
}
