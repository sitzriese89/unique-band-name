//! Points and the little arithmetic on them. Sines and roots come from `libm`, never from the
//! platform.

/// x to the right, y down.
pub type Point = [f64; 2];

pub(crate) fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

pub(crate) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

pub(crate) fn mul(a: Point, k: f64) -> Point {
    [a[0] * k, a[1] * k]
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(crate) fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub(crate) fn length(a: Point) -> f64 {
    libm::sqrt(dot(a, a))
}

pub(crate) fn distance(a: Point, b: Point) -> f64 {
    length(sub(a, b))
}

/// The direction of `a`, or nothing for a point.
pub(crate) fn unit(a: Point) -> Point {
    let l = length(a);
    if l < 1e-12 {
        [0.0, 0.0]
    } else {
        mul(a, 1.0 / l)
    }
}

/// `a` turned by a right angle.
pub(crate) fn normal(a: Point) -> Point {
    [-a[1], a[0]]
}

pub(crate) fn rotate(a: Point, angle: f64) -> Point {
    let (s, c) = (libm::sin(angle), libm::cos(angle));
    [a[0] * c - a[1] * s, a[0] * s + a[1] * c]
}

/// The angle from direction `a` to direction `b`, from -π to π.
pub(crate) fn angle(a: Point, b: Point) -> f64 {
    libm::atan2(cross(a, b), dot(a, b))
}

/// The signed area of a closed contour.
pub(crate) fn area(contour: &[Point]) -> f64 {
    let n = contour.len();
    (0..n)
        .map(|i| cross(contour[i], contour[(i + 1) % n]))
        .sum::<f64>()
        / 2.0
}

/// Left, top, right and bottom; nothing without a point.
pub(crate) fn bounds<'a>(points: impl IntoIterator<Item = &'a Point>) -> Option<[f64; 4]> {
    points.into_iter().fold(None, |b, &[x, y]| {
        let [l, t, r, bottom] = b.unwrap_or([x, y, x, y]);
        Some([l.min(x), t.min(y), r.max(x), bottom.max(y)])
    })
}
