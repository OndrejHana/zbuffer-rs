use std::{cmp, rc::Weak};

use anyhow::{anyhow, Result};
use minifb::{Window, WindowOptions};

fn from_u8_rgb(r: u8, g: u8, b: u8) -> u32 {
    let (r, g, b) = (r as u32, g as u32, b as u32);
    (r << 16) | (g << 8) | b
}

fn from_coords(x: u32, y: u32, width: usize) -> usize {
    (y as usize * width) + x as usize
}

#[derive(Debug, Clone, Copy)]
struct Vertex {
    x: f64,
    y: f64,
    z: f64,
    w: f64,

    r: u8,
    g: u8,
    b: u8,

    u: f64,
    v: f64,

    nx: f64,
    ny: f64,
    nz: f64,
}

impl Vertex {
    fn new(
        x: f64,
        y: f64,
        z: f64,
        r: u8,
        g: u8,
        b: u8,
        u: f64,
        v: f64,
        nx: f64,
        ny: f64,
        nz: f64,
    ) -> Vertex {
        Vertex {
            x,
            y,
            z,
            w: 1.0,
            r,
            g,
            b,
            u,
            v,
            nx,
            ny,
            nz,
        }
    }

    fn dehomogenize(&self) -> Vertex {
        Vertex::new(
            self.x / self.w,
            self.y / self.w,
            self.z / self.w,
            self.r,
            self.g,
            self.b,
            self.u,
            self.v,
            self.nx,
            self.ny,
            self.nz,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct ScreenVertex {
    x: u32,
    y: u32,
    z: f64,

    r: u8,
    g: u8,
    b: u8,
}

impl ScreenVertex {
    fn from_vertex(v: &Vertex, width: usize, height: usize) -> ScreenVertex {
        let x = (v.x + 1.0) * 0.5 * width as f64;
        let y = (1.0 - v.y) * 0.5 * height as f64;

        ScreenVertex {
            x: x.round() as u32,
            y: y.round() as u32,
            z: v.z,
            r: v.r,
            g: v.g,
            b: v.b,
        }
    }
}

#[derive(Debug)]
enum Primitive {
    Triangle(ScreenVertex, ScreenVertex, ScreenVertex),
    Line(ScreenVertex, ScreenVertex),
    Point(ScreenVertex),
}

impl Primitive {
    fn rasterize(&self, buffer: &mut [u32], width: usize) {
        match self {
            Self::Point(p) => rasterize_point(*p, buffer, width),
            Self::Line(p2, p1) => {}
            Self::Triangle(p0, p1, p2) => rasterize_triangle(*p0, *p1, *p2, buffer, width),
        }
    }
}

fn rasterize_point(p: ScreenVertex, buffer: &mut [u32], width: usize) {
    buffer[from_coords(p.x, p.y, width)] = from_u8_rgb(p.r, p.g, p.b);
}

fn get_bounding_rect(p0: ScreenVertex, p1: ScreenVertex, p2: ScreenVertex) -> (u32, u32, u32, u32) {
    let xmin = cmp::min(cmp::min(p0.x, p1.x), p2.x);
    let xmax = cmp::max(cmp::max(p0.x, p1.x), p2.x);
    let ymin = cmp::min(cmp::min(p0.y, p1.y), p2.y);
    let ymax = cmp::max(cmp::max(p0.y, p1.y), p2.y);

    (xmin, xmax, ymin, ymax)
}

fn edge_fn_cw(x0: u32, y0: u32, x1: u32, y1: u32, px: u32, py: u32) -> f64 {
    let x0 = x0 as f64;
    let y0 = y0 as f64;
    let x1 = x1 as f64;
    let y1 = y1 as f64;
    let px = px as f64;
    let py = py as f64;

    (x1 - x0) * (py - y0) - (y1 - y0) * (px - x1)
}

fn rasterize_cw_triangle(
    p0: ScreenVertex,
    p1: ScreenVertex,
    p2: ScreenVertex,
    buffer: &mut [u32],
    width: usize,
) {
    let (xmin, xmax, ymin, ymax) = get_bounding_rect(p0, p1, p2);

    let abc = edge_fn_cw(p0.x, p0.y, p1.x, p1.y, p2.x, p2.y);

    for x in xmin..=xmax {
        for y in ymin..=ymax {
            let bcp = edge_fn_cw(p1.x, p1.y, p2.x, p2.y, x, y);
            let cap = edge_fn_cw(p2.x, p2.y, p0.x, p0.y, x, y);
            let abp = edge_fn_cw(p0.x, p0.y, p1.x, p1.y, x, y);

            if bcp >= 0.0 && cap >= 0.0 && abp >= 0.0 {
                let w0 = bcp / abc;
                let w1 = cap / abc;
                let w2 = abp / abc;

                let pr =
                    ((p0.r as f64 * w0) + (p1.r as f64 * w1) + (p2.r as f64 * w2)).round() as u8;
                let pg =
                    ((p0.g as f64 * w0) + (p1.g as f64 * w1) + (p2.g as f64 * w2)).round() as u8;
                let pb =
                    ((p0.b as f64 * w0) + (p1.b as f64 * w1) + (p2.b as f64 * w2)).round() as u8;

                buffer[from_coords(x, y, width)] = from_u8_rgb(pr, pg, pb);
            }
        }
    }
}

fn edge_fn_ccw(x0: u32, y0: u32, x1: u32, y1: u32, px: u32, py: u32) -> f64 {
    let x0 = x0 as f64;
    let y0 = y0 as f64;
    let x1 = x1 as f64;
    let y1 = y1 as f64;
    let px = px as f64;
    let py = py as f64;

    (px - x0) * (y1 - y0) - (py - y0) * (x1 - x0)
}

fn rasterize_ccw_triangle(
    p0: ScreenVertex,
    p1: ScreenVertex,
    p2: ScreenVertex,
    buffer: &mut [u32],
    width: usize,
) {
    let (xmin, xmax, ymin, ymax) = get_bounding_rect(p0, p1, p2);

    let abc = edge_fn_ccw(p0.x, p0.y, p1.x, p1.y, p2.x, p2.y);

    for x in xmin..=xmax {
        for y in ymin..=ymax {
            let bcp = edge_fn_ccw(p1.x, p1.y, p2.x, p2.y, x, y);
            let cap = edge_fn_ccw(p2.x, p2.y, p0.x, p0.y, x, y);
            let abp = edge_fn_ccw(p0.x, p0.y, p1.x, p1.y, x, y);

            if bcp >= 0.0 && cap >= 0.0 && abp >= 0.0 {
                let w0 = bcp / abc;
                let w1 = cap / abc;
                let w2 = abp / abc;

                let pr = (p0.r as f64 * w0) + (p1.r as f64 * w1) + (p2.r as f64 * w2);
                let pg = (p0.g as f64 * w0) + (p1.g as f64 * w1) + (p2.g as f64 * w2);
                let pb = (p0.b as f64 * w0) + (p1.b as f64 * w1) + (p2.b as f64 * w2);

                let pr = pr.round() as u8;
                let pg = pg.round() as u8;
                let pb = pb.round() as u8;

                buffer[from_coords(x, y, width)] = from_u8_rgb(pr, pg, pb);
            }
        }
    }
}

fn rasterize_triangle(
    p0: ScreenVertex,
    p1: ScreenVertex,
    p2: ScreenVertex,
    buffer: &mut [u32],
    width: usize,
) {
    if edge_fn_cw(p0.x, p0.y, p1.x, p1.y, p2.x, p2.y) > 0.0 {
        rasterize_cw_triangle(p0, p1, p2, buffer, width);
    } else {
        rasterize_ccw_triangle(p0, p1, p2, buffer, width);
    }
}

#[derive(Debug)]
enum VertexBufferObject {
    Points,
    Lines,
    LineStrip,
    LineLoop,
    Triangles,
    TriangleStrip,
    TriangleFan,
}

#[derive(Debug)]
struct Part {
    vbo: VertexBufferObject,
    start_index: usize,
    count: usize,
}

#[derive(Debug)]
struct Solid {
    vertex_buffer: Vec<Vertex>,
    index_buffer: Vec<usize>,
    parts_buffer: Vec<Part>,
}

impl Solid {
    fn get_vertex_by_ib(&self, index: usize) -> Result<Vertex> {
        let vbi = self
            .index_buffer
            .get(index)
            .ok_or(anyhow!("IB value not found"))?;
        self.vertex_buffer
            .get(*vbi)
            .copied()
            .ok_or(anyhow!("IB value not in VB"))
    }

    fn to_primitives(&self, width: usize, height: usize) -> Result<Vec<Primitive>> {
        let mut primitives = Vec::new();
        for part in self.parts_buffer.iter() {
            match part.vbo {
                VertexBufferObject::Triangles => {
                    for i in 0..part.count {
                        primitives.push(Primitive::Triangle(
                            ScreenVertex::from_vertex(
                                &self.get_vertex_by_ib(part.start_index + i)?,
                                width,
                                height,
                            ),
                            ScreenVertex::from_vertex(
                                &self.get_vertex_by_ib(part.start_index + i + 1)?,
                                width,
                                height,
                            ),
                            ScreenVertex::from_vertex(
                                &self.get_vertex_by_ib(part.start_index + i + 2)?,
                                width,
                                height,
                            ),
                        ));
                    }
                }
                _ => todo!("VBO not implemented"),
            }
        }
        Ok(primitives)
    }
}

fn create_scene() -> Vec<Solid> {
    vec![Solid {
        vertex_buffer: vec![
            Vertex::new(0.0, 0.0, 0.0, 255, 0, 0, 0.0, 0.0, 0.0, 0.0, 0.0),
            Vertex::new(0.0, 0.0, 0.0, 0, 255, 0, 0.0, 0.0, 0.0, 0.0, 0.0),
            Vertex::new(0.0, 0.0, 0.0, 0, 0, 255, 0.0, 0.0, 0.0, 0.0, 0.0),
        ],
        index_buffer: vec![0, 1, 2],
        parts_buffer: vec![Part {
            vbo: VertexBufferObject::Triangles,
            count: 1,
            start_index: 0,
        }],
    }]
}

fn setup_window(width: usize, height: usize, fps: usize) -> Result<Window> {
    let mut window = Window::new("project zbuffer", width, height, WindowOptions::default())?;
    window.set_target_fps(fps);
    Ok(window)
}

fn pipeline(scene: &[Solid], buffer: &mut [u32], width: usize, height: usize) {
    for solid in scene {
        match solid.to_primitives(width, height) {
            Ok(primitives) => {
                for p in primitives {
                    p.rasterize(buffer, width);
                }
            }
            Err(e) => println!("could not rasterize solid: {e:?}"),
        }
    }
}

fn game_loop(
    window: &mut Window,
    buffer: &mut [u32],
    scene: &[Solid],
    width: usize,
    height: usize,
) {
    while window.is_open() {
        pipeline(scene, buffer, width, height);
        window.update_with_buffer(&buffer, width, height).unwrap();
    }
}

fn main() {
    let width = 800;
    let height = 600;
    game_loop(
        &mut setup_window(width, height, 60).unwrap(),
        &mut vec![0; width * height],
        &create_scene(),
        width,
        height,
    );
}
