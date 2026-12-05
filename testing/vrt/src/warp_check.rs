//! The warp item drawn by the three backends: a checkerboard laid onto a quadrilateral in
//! perspective, `typecore-raster`'s pixels against `rsvg-convert`'s of the SVG and
//! `pdftocairo`'s of the PDF.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Command;

    use typecore_color::{ResolvedColor, Rgb};
    use typecore_draw::{
        DisplayList, Fill, FillRule, Group, Item, Paint, Path, PathItem, Point, Rect, Warp,
        WarpCell,
    };
    use typeslides_render::slide_fragment;

    use crate::diff::{difference, read_png};
    use crate::raster::{on_white, write_png};
    use crate::svg::rasterize;

    /// A 320 x 240 list holding a warp of an 8 x 8 checkerboard of 20 px squares, laid in four
    /// cells (two quads, two triangles each) onto a trapezoid, the far half shaded.
    fn list() -> DisplayList {
        let mut squares = Vec::new();
        for r in 0..8 {
            for c in 0..8 {
                let colour = if (r + c) % 2 == 0 {
                    Rgb::new(200, 30, 30)
                } else {
                    Rgb::new(30, 30, 200)
                };
                squares.push(Item::Path(PathItem::filled(
                    Path::rect(Rect::new(
                        40.0 + f64::from(c) * 20.0,
                        40.0 + f64::from(r) * 20.0,
                        20.0,
                        20.0,
                    ))
                    .expect("a square"),
                    Fill {
                        paint: Paint::Solid(ResolvedColor::opaque(colour)),
                        rule: FillRule::NonZero,
                    },
                )));
            }
        }
        let p = Point::new;
        let (tl, tr, br, bl, tm, bm) = (
            p(40.0, 40.0),
            p(200.0, 40.0),
            p(200.0, 200.0),
            p(40.0, 200.0),
            p(120.0, 40.0),
            p(120.0, 200.0),
        );
        let (qtl, qtr, qbr, qbl, qtm, qbm) = (
            p(60.0, 20.0),
            p(290.0, 60.0),
            p(290.0, 180.0),
            p(60.0, 220.0),
            p(175.0, 40.0),
            p(175.0, 200.0),
        );
        let cells = vec![
            WarpCell {
                from: [tl, tm, bm],
                to: [qtl, qtm, qbm],
                shade: 0.0,
            },
            WarpCell {
                from: [tl, bm, bl],
                to: [qtl, qbm, qbl],
                shade: 0.0,
            },
            WarpCell {
                from: [tm, tr, br],
                to: [qtm, qtr, qbr],
                shade: 0.3,
            },
            WarpCell {
                from: [tm, br, bm],
                to: [qtm, qbr, qbm],
                shade: 0.3,
            },
        ];
        let warp = Warp::new(
            Group::new(squares),
            Rect::new(40.0, 40.0, 160.0, 160.0),
            cells,
        )
        .expect("a warp");
        let mut list = DisplayList::new(320.0, 240.0).expect("a list");
        list.items = vec![Item::Warp(warp)];
        list.validate().expect("valid");
        list
    }

    #[test]
    fn the_backends_draw_a_warp_alike() {
        let list = list();
        let dir = std::env::temp_dir().join(format!("typeslides-warp-check-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("a folder");
        let raster = on_white(&list, &[]).expect("rasters");
        write_png(&raster, &dir.join("raster.png")).expect("writes");
        // The cells' edges are aliased in the raster and smooth in the other two; the faces
        // between them agree.
        let edges = 320 * 240 / 25;
        {
            let svg = typecore_svg::write_svg(&list, &[], &slide_fragment).expect("writes SVG");
            fs::write(dir.join("warp.svg"), svg).expect("writes");
            rasterize(&dir.join("warp.svg"), &dir.join("svg.png")).expect("rasterizes");
            let d = difference(&raster, &read_png(&dir.join("svg.png")).expect("reads"));
            assert!(d.strong < edges, "svg: {d:?}");
        }
        {
            let pdf = typecore_pdf::export(
                &[typecore_pdf::PdfPage::new(&list, &[])],
                &Default::default(),
            )
            .expect("writes PDF");
            fs::write(dir.join("warp.pdf"), pdf.pdf).expect("writes");
            let status = Command::new("pdftocairo")
                .args(["-r", "96", "-png", "-singlefile"])
                .arg(dir.join("warp.pdf"))
                .arg(dir.join("pdf"))
                .status()
                .expect("runs pdftocairo");
            assert!(status.success());
            let d = difference(&raster, &read_png(&dir.join("pdf.png")).expect("reads"));
            assert!(d.strong < edges, "pdf: {d:?}");
        }
        fs::remove_dir_all(&dir).expect("removes");
    }
}
