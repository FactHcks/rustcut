use glam::{Mat4, Vec3};
use rustcut_core::Transform2D;

/// Builds a forward 2D/2.5D transform matrix in canvas NDC `[-1, 1]` space (accounting for aspect
/// ratio so rotation does not shear), and returns its inverse for fragment-shader sampling.
pub fn build_inverse_transform_matrix(tf: &Transform2D, canvas_aspect: f32) -> Mat4 {
    let aspect = canvas_aspect.max(0.01);

    let sx = tf.scale[0].clamp(0.001, 50.0);
    let sy = tf.scale[1].clamp(0.001, 50.0);
    let tx = tf.position[0] * 2.0;
    let ty = -tf.position[1] * 2.0;
    let ax = tf.anchor[0] * 2.0;
    let ay = -tf.anchor[1] * 2.0;

    let rot_z = -tf.rotation_deg.to_radians();
    let tilt_x = tf.tilt_deg[0].to_radians();
    let tilt_y = tf.tilt_deg[1].to_radians();

    // Aspect correction so rotation is isotropic in screen pixels
    let to_isotropic = Mat4::from_scale(Vec3::new(aspect, 1.0, 1.0));
    let from_isotropic = Mat4::from_scale(Vec3::new(1.0 / aspect, 1.0, 1.0));

    let anchor_shift = Mat4::from_translation(Vec3::new(-ax, -ay, 0.0));
    let anchor_unshirt = Mat4::from_translation(Vec3::new(ax, ay, 0.0));
    let scale_mat = Mat4::from_scale(Vec3::new(sx, sy, 1.0));

    // 2.5D rotation (Z + optional X/Y perspective tilt)
    let rot_mat = Mat4::from_rotation_z(rot_z)
        * Mat4::from_rotation_y(tilt_y)
        * Mat4::from_rotation_x(tilt_x);

    // Subtle 2.5D perspective projection when tilted
    let has_tilt = tf.tilt_deg[0].abs() > 0.01 || tf.tilt_deg[1].abs() > 0.01;
    let persp = if has_tilt {
        let mut p = Mat4::IDENTITY;
        p.z_axis.w = -0.35;
        p
    } else {
        Mat4::IDENTITY
    };

    let translate_mat = Mat4::from_translation(Vec3::new(tx, ty, 0.0));

    let forward = translate_mat
        * from_isotropic
        * persp
        * anchor_unshirt
        * rot_mat
        * scale_mat
        * anchor_shift
        * to_isotropic;

    forward.inverse()
}
