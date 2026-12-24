//! The geometry of the server map: which part of the world it shows and how its grid is spaced.
//!
//! World x grows to the right and y upwards, as the server counts them.
use crate::server::distance;

/// World units one point of the screen covers, at both ends of the zoom.
const CLOSEST: f32 = 0.02;
const WIDEST: f32 = 40.;
/// Somebody alone is shown with this much world around, in units.
const LEAST: f32 = 60.;

/// The part of the world on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Camera {
    pub center: [f32; 2],
    /// World units per point.
    pub scale: f32,
}

impl Camera {
    /// Everybody on a chart of this size, with room around.
    pub(crate) fn around(places: &[[f32; 2]], [w, h]: [f32; 2]) -> Option<Self> {
        let first = *places.first()?;
        let (low, high) = places.iter().fold((first, first), |(low, high), &[x, y]| {
            (
                [low[0].min(x), low[1].min(y)],
                [high[0].max(x), high[1].max(y)],
            )
        });
        let span = |at: usize| ((high[at] - low[at]) * 1.5).max(LEAST);
        Some(Self {
            center: [low[0].midpoint(high[0]), low[1].midpoint(high[1])],
            scale: (span(0) / w.max(1.))
                .max(span(1) / h.max(1.))
                .clamp(CLOSEST, WIDEST),
        })
    }

    pub(crate) fn to_screen(self, [x, y]: [f32; 2], [w, h]: [f32; 2]) -> [f32; 2] {
        [
            w / 2. + (x - self.center[0]) / self.scale,
            h / 2. - (y - self.center[1]) / self.scale,
        ]
    }

    pub(crate) fn to_world(self, [x, y]: [f32; 2], [w, h]: [f32; 2]) -> [f32; 2] {
        [
            self.center[0] + (x - w / 2.) * self.scale,
            self.center[1] - (y - h / 2.) * self.scale,
        ]
    }

    /// The same chart moved by this many points, as a hand drags it.
    pub(crate) fn panned(self, [dx, dy]: [f32; 2]) -> Self {
        Self {
            center: [
                self.center[0] - dx * self.scale,
                self.center[1] + dy * self.scale,
            ],
            ..self
        }
    }

    /// Closer or further away, without moving what is under `at`.
    pub(crate) fn zoomed(self, by: f32, at: [f32; 2], size: [f32; 2]) -> Self {
        let scale = (self.scale * by).clamp(CLOSEST, WIDEST);
        let [x, y] = self.to_world(at, size);
        Self {
            center: [
                x - (at[0] - size[0] / 2.) * scale,
                y + (at[1] - size[1] / 2.) * scale,
            ],
            scale,
        }
    }

    /// Whether all of them are on the chart, and not at its very edge.
    pub(crate) fn shows(self, places: &[[f32; 2]], [w, h]: [f32; 2]) -> bool {
        const EDGE: f32 = 32.;
        places.iter().all(|place| {
            let [x, y] = self.to_screen(*place, [w, h]);
            (EDGE..=w - EDGE).contains(&x) && (EDGE..=h - EDGE).contains(&y)
        })
    }
}

/// What a mark on the chart stands for. Today the world server only logs players; each future
/// kind of entity gets its own variant and is drawn on its own layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntityKind {
    Player,
}
impl EntityKind {
    /// The layer this kind of entity is shown on.
    pub(crate) fn layer(self) -> Layer {
        match self {
            Self::Player => Layer::Players,
        }
    }
}

/// One thing on the chart, chosen by its kind and its key: a player is keyed by its port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EntityId {
    pub kind: EntityKind,
    pub key: u64,
}
impl EntityId {
    pub(crate) fn player(port: u16) -> Self {
        Self {
            kind: EntityKind::Player,
            key: u64::from(port),
        }
    }
    pub(crate) fn port(self) -> Option<u16> {
        (self.kind == EntityKind::Player)
            .then(|| u16::try_from(self.key).ok())
            .flatten()
    }
}

/// The layers drawn over the chart that a person can switch off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layer {
    Players,
    Paths,
    Views,
}
/// Which layers are on. Players stay on; paths and view sectors can be hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Layers {
    paths: bool,
    views: bool,
}
impl Default for Layers {
    fn default() -> Self {
        Self {
            paths: true,
            views: true,
        }
    }
}
impl Layers {
    pub(crate) fn is_on(self, layer: Layer) -> bool {
        match layer {
            Layer::Players => true,
            Layer::Paths => self.paths,
            Layer::Views => self.views,
        }
    }
    pub(crate) fn flip(&mut self, layer: Layer) {
        match layer {
            Layer::Players => {}
            Layer::Paths => self.paths = !self.paths,
            Layer::Views => self.views = !self.views,
        }
    }
}

/// What the map page remembers.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Map {
    /// None until somebody stands somewhere.
    pub camera: Option<Camera>,
    /// The person moved the chart, so it stays where they left it.
    pub is_held: bool,
    /// The chart's size in points, once it was laid out.
    pub size: [f32; 2],
    /// The chosen entity. A player is keyed by its port.
    pub selected: Option<EntityId>,
    pub layers: Layers,
    /// Where the pointer is, in points.
    pub pointer: Option<[f32; 2]>,
    /// The chart as it was when a hand took hold of it.
    grabbed: Option<Camera>,
}

impl Map {
    /// Moves the chart only when somebody leaves it: a chart that slides along with every step
    /// hides that they walk.
    pub(crate) fn follow(&mut self, places: &[[f32; 2]]) {
        let is_out = self
            .camera
            .is_none_or(|camera| !self.is_held && !camera.shows(places, self.size));
        if is_out && self.size[0] > 0. {
            self.show_all(places);
        }
    }

    pub(crate) fn show_all(&mut self, places: &[[f32; 2]]) {
        self.is_held = false;
        self.camera = Camera::around(places, self.size).or(self.camera);
    }

    /// Puts one place in the middle, unless it is on the chart already.
    pub(crate) fn reveal(&mut self, place: [f32; 2]) {
        let size = self.size;
        if let Some(camera) = &mut self.camera
            && !camera.shows(&[place], size)
        {
            camera.center = place;
            self.is_held = true;
        }
    }

    pub(crate) fn pan(&mut self, by: [f32; 2]) {
        self.change(|camera, _| camera.panned(by));
    }

    pub(crate) fn grab(&mut self) {
        self.grabbed = self.camera;
    }

    /// Moves the chart as far as the hand that holds it went since then.
    pub(crate) fn drag(&mut self, by: [f32; 2]) {
        if let Some(start) = self.grabbed
            && by[0].hypot(by[1]) > 0.
        {
            self.camera = Some(start.panned(by));
            self.is_held = true;
        }
    }

    pub(crate) fn zoom(&mut self, by: f32, at: Option<[f32; 2]>) {
        self.change(|camera, size| camera.zoomed(by, at.unwrap_or(size.map(|v| v / 2.)), size));
    }

    fn change(&mut self, change: impl FnOnce(Camera, [f32; 2]) -> Camera) {
        if let Some(camera) = self.camera {
            self.camera = Some(change(camera, self.size));
            self.is_held = true;
        }
    }
}

/// The smallest of 1, 2 and 5 times a power of ten that is not below `least`.
pub(crate) fn round_step(least: f32) -> f32 {
    let power = 10_f32.powf(least.log10().floor());
    [1., 2., 5., 10.]
        .map(|step| step * power)
        .into_iter()
        .find(|step| *step >= least * 0.999)
        .unwrap_or(least)
}

/// Every multiple of `step` between both ends.
pub(crate) fn multiples(step: f32, from: f32, to: f32) -> Vec<f32> {
    let first = (from / step).ceil() as i32;
    let last = (to / step).floor() as i32;
    #[expect(
        clippy::cast_precision_loss,
        reason = "counts of grid lines, far below 2^23"
    )]
    (first..=last).map(|at| at as f32 * step).collect()
}

/// The points of a path without those too close on screen to be told apart.
pub(crate) fn thinned(points: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    let last = points.last().copied();
    let mut kept: Vec<[f32; 2]> = Vec::new();
    for point in points {
        if kept
            .last()
            .is_none_or(|before| distance(*before, point) >= 2.)
            || Some(point) == last
        {
            kept.push(point);
        }
    }
    kept
}

/// The space a player's mark takes on each side of its middle, in points.
pub(crate) const MARK: f32 = 16.;
/// The height of a name beside a mark.
pub(crate) const NAME: f32 = 32.;

/// The top left corner of the name beside each mark. A name goes to the right, or to the first
/// side where it covers no mark and no other name: players often stand next to each other.
pub(crate) fn place_names(marks: &[[f32; 2]], widths: &[f32]) -> Vec<[f32; 2]> {
    let mut taken: Vec<[f32; 4]> = marks
        .iter()
        .map(|[x, y]| [x - MARK, y - MARK, x + MARK, y + MARK])
        .collect();
    let mut placed = Vec::with_capacity(marks.len());
    for (&[x, y], &w) in marks.iter().zip(widths) {
        let middle = y - NAME / 2.;
        let sides = [
            [x + MARK, middle],
            [x - MARK - w, middle],
            [x - w / 2., y + MARK],
            [x - w / 2., y - MARK - NAME],
        ];
        let is_free = |[left, top]: &[f32; 2]| {
            taken
                .iter()
                .all(|[l, t, r, b]| left + w <= *l || left >= r || top + NAME <= *t || top >= b)
        };
        let corner = sides.into_iter().find(is_free).unwrap_or(sides[0]);
        taken.push([corner[0], corner[1], corner[0] + w, corner[1] + NAME]);
        placed.push(corner);
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [800., 600.];

    fn is_near([ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> bool {
        (ax - bx).abs() < 0.05 && (ay - by).abs() < 0.05
    }

    #[test]
    fn everybody_fits_and_y_grows_upwards() {
        let places = [[9341., 2789.], [9356., 2746.]];
        let camera = Camera::around(&places, SIZE).expect("two places");
        assert!(camera.shows(&places, SIZE));
        let [_, a] = camera.to_screen(places[0], SIZE);
        let [_, b] = camera.to_screen(places[1], SIZE);
        assert!(a < b, "the larger y is higher up: {a} {b}");
        // Somebody alone does not fill the chart.
        let alone = Camera::around(&places[..1], SIZE).expect("a place");
        assert!((alone.scale - LEAST / SIZE[1]).abs() < 1e-6);
        assert_eq!(Camera::around(&[], SIZE), None);
    }

    #[test]
    fn a_place_goes_to_the_screen_and_back() {
        let camera = Camera {
            center: [9000., 2700.],
            scale: 0.25,
        };
        for place in [[9000., 2700.], [9042.5, 2688.25], [8950., 2790.]] {
            let there = camera.to_screen(place, SIZE);
            assert!(is_near(camera.to_world(there, SIZE), place));
        }
    }

    #[test]
    fn zooming_keeps_what_is_under_the_pointer() {
        let mut camera = Camera {
            center: [9000., 2700.],
            scale: 0.5,
        };
        let at = [120., 480.];
        let place = camera.to_world(at, SIZE);
        for by in [0.8, 0.8, 1.7] {
            camera = camera.zoomed(by, at, SIZE);
            assert!(is_near(camera.to_screen(place, SIZE), at));
        }
        for _ in 0..200 {
            camera = camera.zoomed(1.5, at, SIZE);
        }
        assert!((camera.scale - WIDEST).abs() < f32::EPSILON);
    }

    #[test]
    fn a_dragged_chart_follows_the_hand() {
        let camera = Camera {
            center: [0., 0.],
            scale: 2.,
        };
        let place = [10., 10.];
        let [x, y] = camera.to_screen(place, SIZE);
        let moved = camera.panned([30., -12.]).to_screen(place, SIZE);
        assert!(is_near(moved, [x + 30., y - 12.]));
    }

    #[test]
    fn the_chart_moves_only_when_somebody_leaves_it() {
        let mut map = Map {
            size: SIZE,
            ..Map::default()
        };
        map.follow(&[]);
        assert_eq!(map.camera, None);
        map.follow(&[[100., 100.]]);
        let first = map.camera.expect("somebody is there");
        map.follow(&[[110., 95.]]);
        assert_eq!(map.camera, Some(first));
        map.follow(&[[400., 95.]]);
        assert_ne!(map.camera, Some(first));
        // Once the person moved it, it stays there until they ask to see everybody.
        map.pan([900., 0.]);
        let left = map.camera;
        map.follow(&[[400., 95.]]);
        assert_eq!(map.camera, left);
        map.show_all(&[[400., 95.]]);
        assert!(map.camera.is_some_and(|c| c.shows(&[[400., 95.]], SIZE)));
        assert!(!map.is_held);
    }

    #[test]
    fn a_hand_moves_the_chart_from_where_it_took_it() {
        let mut map = Map {
            size: SIZE,
            ..Map::default()
        };
        map.follow(&[[100., 100.]]);
        let start = map.camera.expect("somebody is there");
        map.grab();
        map.drag([0., 0.]);
        assert!(!map.is_held, "a click does not move the chart");
        for by in [[10., 0.], [25., 5.], [40., -8.]] {
            map.drag(by);
        }
        assert_eq!(map.camera, Some(start.panned([40., -8.])));
        assert!(map.is_held);
    }

    #[test]
    fn names_of_players_side_by_side_do_not_cover_each_other() {
        let marks = [[100., 100.], [120., 102.], [110., 118.]];
        let widths = [70., 80., 60.];
        let corners = place_names(&marks, &widths);
        let boxes: Vec<_> = corners.iter().zip(widths).collect();
        for (at, ([ax, ay], aw)) in boxes.iter().enumerate() {
            for ([bx, by], bw) in &boxes[at + 1..] {
                let apart = ax + aw <= *bx || bx + bw <= *ax || (ay - by).abs() >= NAME;
                assert!(apart, "{corners:?}");
            }
        }
        // Somebody alone has the name on the right.
        assert_eq!(
            place_names(&marks[..1], &widths[..1]),
            [[100. + MARK, 100. - NAME / 2.]]
        );
    }

    #[test]
    fn the_grid_has_round_steps() {
        let steps = [0.7, 1., 3., 12., 50., 51., 700.].map(round_step);
        assert_eq!(steps, [1., 1., 5., 20., 50., 100., 1000.]);
        assert_eq!(multiples(20., 9341., 9399.), [9360., 9380.]);
        assert_eq!(multiples(5., -7., 6.), [-5., 0., 5.]);
    }

    #[test]
    fn layers_switch_off_and_on_again() {
        let mut layers = Layers::default();
        for layer in [Layer::Players, Layer::Paths, Layer::Views] {
            assert!(layers.is_on(layer), "{layer:?}");
        }
        layers.flip(Layer::Players);
        assert!(layers.is_on(Layer::Players), "players stay on");
        for layer in [Layer::Paths, Layer::Views] {
            layers.flip(layer);
            assert!(!layers.is_on(layer), "{layer:?}");
            layers.flip(layer);
            assert!(layers.is_on(layer), "{layer:?}");
        }
        assert_eq!(EntityId::player(27001).port(), Some(27001));
        assert_eq!(EntityKind::Player.layer(), Layer::Players);
        assert_eq!(
            EntityId::player(27001),
            EntityId {
                kind: EntityKind::Player,
                key: 27001
            }
        );
    }

    #[test]
    fn a_thinned_path_keeps_both_ends() {
        let path = vec![[0., 0.], [0.5, 0.], [1., 0.], [2.5, 0.], [2.6, 0.]];
        assert_eq!(thinned(path), [[0., 0.], [2.5, 0.], [2.6, 0.]]);
        assert!(thinned(Vec::new()).is_empty());
    }
}
