//! Whether the outlines of a logo are sound: the polygons of its layers, and the curves of its
//! SVG, flattened.

use ubn_logo::Logo;

type Point = [f64; 2];

pub fn check(logo: &Logo, what: &str) {
    assert!(!logo.layers.is_empty(), "{what}: no layer");
    for layer in &logo.layers {
        assert!(!layer.shape.is_empty(), "{what}: an empty layer");
        for contour in &layer.shape {
            sound(contour, what, "polygon");
            for [x, y] in contour {
                assert!(
                    (-0.5..=logo.width + 0.5).contains(x) && (-0.5..=logo.height + 0.5).contains(y),
                    "{what}: ({x}, {y}) is outside {} by {}",
                    logo.width,
                    logo.height
                );
            }
        }
    }
    let svg = logo.svg();
    let paths: Vec<&str> = svg.split(" d=\"").skip(1).collect();
    assert_eq!(
        paths.len(),
        logo.layers.len(),
        "{what}: a path for each layer"
    );
    for d in paths {
        let contours = flatten(d.split('"').next().unwrap());
        assert!(!contours.is_empty(), "{what}: an empty path");
        for contour in &contours {
            sound(contour, what, "path");
        }
    }
}

/// At least three points, finite, with an area, and no edge that crosses another.
fn sound(contour: &[Point], what: &str, kind: &str) {
    let n = contour.len();
    assert!(n >= 3, "{what}: a {kind} of {n} points");
    assert!(
        contour.iter().flatten().all(|v| v.is_finite()),
        "{what}: not a number"
    );
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (contour[i], contour[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    assert!(area.abs() > 1.0, "{what}: a {kind} without an area");
    // Edges by their left end, so that only those that overlap in x are compared.
    let left = |e: &(Point, Point)| e.0[0].min(e.1[0]);
    let mut edges: Vec<(Point, Point)> =
        (0..n).map(|i| (contour[i], contour[(i + 1) % n])).collect();
    edges.sort_by(|a, b| left(a).total_cmp(&left(b)));
    for (i, &(a, b)) in edges.iter().enumerate() {
        let right = a[0].max(b[0]);
        for &(c, d) in edges[i + 1..].iter().take_while(|e| left(e) <= right) {
            assert!(
                !cross(a, b, c, d),
                "{what}: a {kind} crosses itself at {a:?} {b:?} and {c:?} {d:?}"
            );
        }
    }
}

/// Whether two edges cross inside both; touching doesn't count.
fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| {
        let v = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        // A point this close to the line counts as on it. Where an outline touches itself,
        // rounding to whole units and fitting curves move it by about as much; a letter is 500
        // units high.
        if v.abs() <= 1.5 * (q[0] - p[0]).hypot(q[1] - p[1]) {
            0.0
        } else {
            v.signum()
        }
    };
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// The contours of path data with `M`, `l`, `h`, `v`, `c` and `z`.
fn flatten(d: &str) -> Vec<Vec<Point>> {
    let mut contours = Vec::new();
    let mut contour: Vec<Point> = Vec::new();
    let mut at = [0.0, 0.0];
    let (mut command, mut numbers): (char, Vec<f64>) = (' ', Vec::new());
    let mut digits = String::new();
    for c in d.chars().chain([' ']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() && digits != "-" {
            numbers.push(digits.parse().unwrap());
            digits.clear();
        }
        let need = match command {
            'M' | 'l' => 2,
            'h' | 'v' => 1,
            'c' => 6,
            _ => usize::MAX,
        };
        if numbers.len() == need {
            let n = &numbers;
            match command {
                'M' => at = [n[0], n[1]],
                'l' => at = [at[0] + n[0], at[1] + n[1]],
                'h' => at[0] += n[0],
                'v' => at[1] += n[0],
                _ => {
                    let p = [
                        at,
                        [at[0] + n[0], at[1] + n[1]],
                        [at[0] + n[2], at[1] + n[3]],
                        [at[0] + n[4], at[1] + n[5]],
                    ];
                    for step in 1..8 {
                        let t = f64::from(step) / 8.0;
                        let s = 1.0 - t;
                        let w = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
                        contour.push([0, 1].map(|i| (0..4).map(|k| p[k][i] * w[k]).sum()));
                    }
                    at = p[3];
                }
            }
            contour.push(at);
            numbers.clear();
        }
        match c {
            '-' => digits.push(c),
            'z' => {
                contour.dedup();
                if contour.first() == contour.last() {
                    contour.pop();
                }
                contours.push(std::mem::take(&mut contour));
                command = ' ';
            }
            'M' | 'l' | 'h' | 'v' | 'c' => command = c,
            _ => {}
        }
    }
    contours
}
