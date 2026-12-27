use crate::context::Context;
use crate::geometry::{SimpleMesh, Triangle};
use nalgebra::{Matrix4, Vector4};

pub fn default_shader(shade: f32) -> char {
    if shade <= 0.20 {
        '.'
    } else if shade <= 0.30 {
        ':'
    } else if shade <= 0.40 {
        '-'
    } else if shade <= 0.50 {
        '='
    } else if shade <= 0.60 {
        '+'
    } else if shade <= 0.70 {
        '*'
    } else if shade <= 0.80 {
        '#'
    } else if shade <= 0.90 {
        '%'
    } else if shade <= 1.0 {
        '@'
    } else {
        ' '
    }
}

// Used in rasterization
fn orient(a: &Vector4<f32>, b: &Vector4<f32>, c: &Vector4<f32>) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn orient_triangle(triangle: &Triangle) -> f32 {
    orient(&triangle.v1, &triangle.v2, &triangle.v3)
}

// Writes multiple meshes to context
pub fn draw_mesh<F>(context: &mut Context, mesh: &SimpleMesh, transform: Matrix4<f32>, shader: F)
where
    F: Fn(f32) -> char,
{
    let mvp = context.utransform * transform;
    for triangle in &mesh.triangles {
        draw_triangle_transformed(context, triangle, mvp, &shader);
    }
}

pub fn draw_triangle<F>(
    context: &mut Context,
    triangle: &Triangle,
    transform: Matrix4<f32>,
    shader: F,
) where
    F: Fn(f32) -> char,
{
    draw_triangle_transformed(context, triangle, context.utransform * transform, &shader);
}

fn draw_triangle_transformed<F>(
    context: &mut Context,
    triangle: &Triangle,
    mvp: Matrix4<f32>,
    shader: &F,
) where
    F: Fn(f32) -> char,
{
    let mut dist_triangle = triangle.clone();
    dist_triangle.mul(mvp);
    let aabb = dist_triangle.aabb(); // Calculate triangle bounds
    let mins: (usize, usize) = (
        aabb.min[0].max(1.0).ceil() as usize,
        aabb.min[1].max(1.0).ceil() as usize,
    );
    let maxs: (usize, usize) = (
        (aabb.max[0] * 2.0).min((context.width - 1) as f32).ceil() as usize,
        aabb.max[1].min((context.height - 1) as f32).ceil() as usize,
    );
    if mins.1 >= maxs.1 {
        return;
    }
    if context.image {
        for y in mins.1..maxs.1 {
            context.frame_buffer[y * context.width + 1] = ('\n', (0, 0, 0));
        }
    }
    if mins.0 >= maxs.0 {
        return;
    }

    let area2 = orient_triangle(&dist_triangle);
    if area2 <= 0.0 || !area2.is_finite() {
        return;
    }

    let v1 = &dist_triangle.v1;
    let v2 = &dist_triangle.v2;
    let v3 = &dist_triangle.v3;
    let a = 1.0 / area2;
    let v1z = v1[2];
    let dz21 = v2[2] - v1z;
    let dz31 = v3[2] - v1z;
    let pixel = (shader(dist_triangle.normal().z), dist_triangle.color);

    let dw0_dx = v2[1] - v3[1];
    let dw0_dy = v3[0] - v2[0];
    let dw1_dx = v3[1] - v1[1];
    let dw1_dy = v1[0] - v3[0];
    let dw2_dx = v1[1] - v2[1];
    let dw2_dy = v2[0] - v1[0];

    let p0 = Vector4::new(mins.0 as f32, mins.1 as f32, 0.0, 0.0);
    let mut w0_row = orient(v2, v3, &p0);
    let mut w1_row = orient(v3, v1, &p0);
    let mut w2_row = orient(v1, v2, &p0);

    let width = context.width;
    let x_end = maxs.0;
    let mut row_off = mins.1 * width;
    for _y in mins.1..maxs.1 {
        let mut w0 = w0_row;
        let mut w1 = w1_row;
        let mut w2 = w2_row;
        for x in mins.0..x_end {
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                let z = v1z + a * (w1 * dz21 + w2 * dz31);
                let id = row_off + x * 2;
                if z < context.z_buffer[id] {
                    context.z_buffer[id] = z;
                    context.frame_buffer[id] = pixel;
                    context.frame_buffer[id + 1] = pixel;
                }
            }
            w0 += dw0_dx;
            w1 += dw1_dx;
            w2 += dw2_dx;
        }
        w0_row += dw0_dy;
        w1_row += dw1_dy;
        w2_row += dw2_dy;
        row_off += width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::AABB;
    use nalgebra::Vector3;

    fn make_context(width: usize, height: usize, image: bool) -> Context {
        let mut ctx = Context::blank(image);
        ctx.width = width;
        ctx.height = height;
        ctx.clear();
        ctx
    }

    fn naive_draw_triangle<F>(
        context: &mut Context,
        triangle: &Triangle,
        transform: Matrix4<f32>,
        shader: &F,
    ) where
        F: Fn(f32) -> char,
    {
        let mut dist_triangle = triangle.clone();
        dist_triangle.mul(context.utransform * transform);
        let aabb = dist_triangle.aabb();
        let mins = (
            aabb.min[0].max(1.0).ceil() as usize,
            aabb.min[1].max(1.0).ceil() as usize,
        );
        let maxs = (
            (aabb.max[0] * 2.0).min((context.width - 1) as f32).ceil() as usize,
            aabb.max[1].min((context.height - 1) as f32).ceil() as usize,
        );
        let a = 1.0 / orient_triangle(&dist_triangle);
        let shade = dist_triangle.normal().z;
        for y in mins.1..maxs.1 {
            for x in mins.0..maxs.0 {
                let p = Vector4::new(x as f32, y as f32, 0.0, 0.0);
                let w0 = orient(&dist_triangle.v2, &dist_triangle.v3, &p);
                let w1 = orient(&dist_triangle.v3, &dist_triangle.v1, &p);
                let w2 = orient(&dist_triangle.v1, &dist_triangle.v2, &p);
                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                    let z = dist_triangle.v1[2]
                        + a * (w1 * (dist_triangle.v2[2] - dist_triangle.v1[2])
                            + w2 * (dist_triangle.v3[2] - dist_triangle.v1[2]));
                    let id = y * context.width + x * 2;
                    if z < context.z_buffer[id] {
                        context.z_buffer[id] = z;
                        let pixel = (shader(shade), dist_triangle.color);
                        context.frame_buffer[id] = pixel;
                        context.frame_buffer[id + 1] = pixel;
                    }
                }
            }
            if context.image {
                context.frame_buffer[y * context.width + 1] = ('\n', (0, 0, 0));
            }
        }
    }

    #[test]
    fn test_draw_triangle_matches_naive_reference() {
        let tris = [
            Triangle {
                color: (255, 0, 0),
                v1: Vector4::new(2.0, 2.0, 1.0, 1.0),
                v2: Vector4::new(20.0, 4.0, 3.0, 1.0),
                v3: Vector4::new(8.0, 18.0, 2.0, 1.0),
            },
            Triangle {
                color: (0, 255, 0),
                v1: Vector4::new(5.0, 5.0, 0.5, 1.0),
                v2: Vector4::new(18.0, 6.0, 2.5, 1.0),
                v3: Vector4::new(10.0, 16.0, 1.5, 1.0),
            },
            // Back-facing triangle (negative area)
            Triangle {
                color: (0, 0, 255),
                v1: Vector4::new(2.0, 2.0, 0.1, 1.0),
                v2: Vector4::new(8.0, 18.0, 0.1, 1.0),
                v3: Vector4::new(20.0, 4.0, 0.1, 1.0),
            },
        ];
        let mut ctx_ref = make_context(64, 32, true);
        let mut ctx_opt = make_context(64, 32, true);
        let id = Matrix4::identity();
        for tri in &tris {
            naive_draw_triangle(&mut ctx_ref, tri, id, &default_shader);
            draw_triangle(&mut ctx_opt, tri, id, default_shader);
        }
        assert_eq!(ctx_ref.frame_buffer, ctx_opt.frame_buffer);
        assert_eq!(ctx_ref.z_buffer.len(), ctx_opt.z_buffer.len());
        for (zr, zo) in ctx_ref.z_buffer.iter().zip(ctx_opt.z_buffer.iter()) {
            assert!((zr - zo).abs() <= 1e-5 || (zr == &f32::MAX && zo == &f32::MAX));
        }
    }

    #[test]
    fn test_draw_triangle_degenerate_zero_area() {
        let collinear = Triangle {
            color: (200, 100, 50),
            v1: Vector4::new(2.0, 2.0, 1.0, 1.0),
            v2: Vector4::new(6.0, 6.0, 2.0, 1.0),
            v3: Vector4::new(10.0, 10.0, 3.0, 1.0),
        };
        let point = Triangle {
            color: (200, 100, 50),
            v1: Vector4::new(5.0, 5.0, 1.0, 1.0),
            v2: Vector4::new(5.0, 5.0, 1.0, 1.0),
            v3: Vector4::new(5.0, 5.0, 1.0, 1.0),
        };
        let mut ctx = make_context(64, 32, true);
        let id = Matrix4::identity();
        draw_triangle(&mut ctx, &collinear, id, default_shader);
        draw_triangle(&mut ctx, &point, id, default_shader);
        assert!(ctx.z_buffer.iter().all(|z| z.is_finite()));
        assert!(ctx.z_buffer.iter().all(|&z| z == f32::MAX));
        // Newline preserved on rows spanned by the collinear triangle's AABB
        assert_eq!(ctx.frame_buffer[2 * 64 + 1].0, '\n');
    }

    #[test]
    fn test_draw_mesh_matches_draw_triangle_with_transform() {
        let mesh = SimpleMesh {
            bounding_box: AABB::new(
                Vector4::new(0.0, 0.0, 0.0, 1.0),
                Vector4::new(10.0, 10.0, 10.0, 1.0),
            ),
            triangles: vec![
                Triangle {
                    color: (10, 20, 30),
                    v1: Vector4::new(1.0, 1.0, 0.0, 1.0),
                    v2: Vector4::new(15.0, 2.0, 1.0, 1.0),
                    v3: Vector4::new(5.0, 12.0, 2.0, 1.0),
                },
                Triangle {
                    color: (40, 50, 60),
                    v1: Vector4::new(3.0, 3.0, 1.0, 1.0),
                    v2: Vector4::new(14.0, 4.0, 0.5, 1.0),
                    v3: Vector4::new(7.0, 14.0, 1.5, 1.0),
                },
            ],
        };
        let xform = Matrix4::new_translation(&Vector3::new(2.0, 3.0, 0.5));
        let mut ctx_a = make_context(64, 32, true);
        let mut ctx_b = make_context(64, 32, true);
        draw_mesh(&mut ctx_a, &mesh, xform, default_shader);
        for tri in &mesh.triangles {
            draw_triangle(&mut ctx_b, tri, xform, default_shader);
        }
        assert_eq!(ctx_a.frame_buffer, ctx_b.frame_buffer);
        assert_eq!(ctx_a.z_buffer, ctx_b.z_buffer);
    }

    #[test]
    fn test_flat_front_facing_has_no_holes() {
        // Front-facing triangle with normal().z == 1.0 (every interior pixel must be '@', never ' ').
        let tri = Triangle {
            color: (255, 255, 255),
            v1: Vector4::new(3.0, 3.0, 1.0, 1.0),
            v2: Vector4::new(23.0, 3.0, 1.0, 1.0),
            v3: Vector4::new(3.0, 23.0, 1.0, 1.0),
        };
        let mut ctx = make_context(64, 32, false);
        draw_triangle(&mut ctx, &tri, Matrix4::identity(), default_shader);
        let mut drawn = 0usize;
        for &(ch, _) in &ctx.frame_buffer {
            if ch != ' ' {
                assert_eq!(ch, '@');
                drawn += 1;
            }
        }
        assert!(drawn > 100);
    }
}
