//! The eight legs as they were drawn. Made by a script from the drawing of the costume (`SpiderLegData.g.cs`), not by hand.

pub struct Leg {
    /// Its pictures are called `hl_spider_<id>_<part>.png`.
    pub id: &'static str,
    /// In front of the body.
    pub near: bool,
    /// Forward, sideways, up.
    pub hip: [f32; 3], pub rest: [f32; 2],
    pub femur: f32, pub tibia: f32, pub lift: f32,
    /// The knee stays below this line of the picture, NaN: anywhere.
    pub knee_top: f32,
    /// Of the group that steps second.
    pub second: bool,
    /// Where each part hangs, in parts of its picture.
    pub pivots: [(f32, f32); 9],
}
pub const PARTS: [&str; 9] = ["femur_s", "femur_m", "femur_l", "tibia_s", "tibia_m", "tibia_l", "knee", "foot", "cuff"];
/// The three pictures of a thigh or a shin are drawn at these parts of its length.
pub const DRAWN: [f32; 3] = [0.65, 0.85, 1.05];
pub const LEGS: [Leg; 8] = [
    Leg { id: "near_IV", near: true, hip: [-50.0, -34.0, 80.0], rest: [-76.0, -46.0], femur: 70.0, tibia: 142.0, lift: 34.0, knee_top: f32::NAN, second: true,
        pivots: [(0.1523, 0.5067), (0.125, 0.5066), (0.1038, 0.5067), (0.0794, 0.491), (0.0607, 0.5055), (0.0488, 0.491), (0.5018, 0.51), (0.4151, 0.4888), (0.4803, 0.4929)] },
    Leg { id: "near_III", near: true, hip: [-22.0, -34.0, 70.0], rest: [-50.0, -80.0], femur: 66.0, tibia: 128.0, lift: 32.0, knee_top: f32::NAN, second: false,
        pivots: [(0.1542, 0.4928), (0.1293, 0.4926), (0.1098, 0.4928), (0.0842, 0.5006), (0.0668, 0.5006), (0.0535, 0.5006), (0.5095, 0.5022), (0.4406, 0.5045), (0.4869, 0.4979)] },
    Leg { id: "near_II", near: true, hip: [10.0, -34.0, 60.0], rest: [6.0, -94.0], femur: 56.0, tibia: 104.0, lift: 28.0, knee_top: 256.0, second: true,
        pivots: [(0.1667, 0.4928), (0.1423, 0.506), (0.1234, 0.506), (0.103, 0.5006), (0.0756, 0.5006), (0.0645, 0.5006), (0.5098, 0.5023), (0.4267, 0.4888), (0.503, 0.4979)] },
    Leg { id: "near_I", near: true, hip: [44.0, -30.0, 52.0], rest: [76.0, -44.0], femur: 61.0, tibia: 100.0, lift: 28.0, knee_top: 252.0, second: false,
        pivots: [(0.1609, 0.5066), (0.1393, 0.4936), (0.1159, 0.4936), (0.1031, 0.491), (0.0866, 0.5057), (0.0708, 0.491), (0.5018, 0.5103), (0.4286, 0.4888), (0.51, 0.482)] },
    Leg { id: "far_IV", near: false, hip: [-48.0, 30.0, 85.0], rest: [-98.0, 6.0], femur: 85.0, tibia: 150.0, lift: 26.0, knee_top: f32::NAN, second: false,
        pivots: [(0.1162, 0.5041), (0.0938, 0.5041), (0.0769, 0.4895), (0.0653, 0.4832), (0.053, 0.4999), (0.0424, 0.4832), (0.4975, 0.5027), (0.4281, 0.5103), (0.5, 0.5)] },
    Leg { id: "far_III", near: false, hip: [-20.0, 30.0, 85.0], rest: [-50.0, 80.0], femur: 80.0, tibia: 140.0, lift: 22.0, knee_top: f32::NAN, second: true,
        pivots: [(0.1231, 0.5034), (0.0964, 0.5034), (0.0825, 0.5034), (0.0694, 0.4941), (0.0564, 0.5108), (0.0453, 0.4941), (0.4927, 0.5075), (0.4152, 0.4929), (0.5, 0.5)] },
    Leg { id: "far_II", near: false, hip: [12.0, 30.0, 85.0], rest: [40.0, 72.0], femur: 80.0, tibia: 140.0, lift: 24.0, knee_top: f32::NAN, second: false,
        pivots: [(0.1185, 0.4887), (0.0964, 0.5034), (0.0829, 0.5034), (0.0694, 0.4941), (0.0564, 0.4941), (0.048, 0.4941), (0.5062, 0.4936), (0.4281, 0.5267), (0.5, 0.5)] },
    Leg { id: "far_I", near: false, hip: [44.0, 30.0, 85.0], rest: [62.0, 36.0], femur: 36.0, tibia: 110.0, lift: 22.0, knee_top: f32::NAN, second: true,
        pivots: [(0.2, 0.5028), (0.1758, 0.4871), (0.1557, 0.4871), (0.0858, 0.4875), (0.0678, 0.505), (0.0525, 0.505), (0.5017, 0.5129), (0.4438, 0.4929), (0.5, 0.5)] },
];
