//! Sample data. None of it is measured: worlds, news and releases are written for the
//! prototype and every screen that shows them carries the "Sample data" tag.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Region {
    Europe,
    Americas,
    AsiaPacific,
}

impl Region {
    pub(crate) const ALL: [Region; 3] = [Region::Europe, Region::Americas, Region::AsiaPacific];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Region::Europe => "Europe",
            Region::Americas => "Americas",
            Region::AsiaPacific => "Asia Pacific",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Online,
    Maintenance,
    Offline,
}

impl Status {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Status::Online => "Online",
            Status::Maintenance => "Maintenance",
            Status::Offline => "Offline",
        }
    }
}

/// How full a world is, in four steps; `Full` worlds have a queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Population {
    Low,
    Medium,
    High,
    Full,
}

impl Population {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Population::Low => "Low",
            Population::Medium => "Medium",
            Population::High => "High",
            Population::Full => "Full",
        }
    }

    /// Lit bars out of four.
    pub(crate) fn bars(self) -> usize {
        match self {
            Population::Low => 1,
            Population::Medium => 2,
            Population::High => 3,
            Population::Full => 4,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Server {
    /// Stable id; the saved preference stores it.
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) region: Region,
    pub(crate) zone: &'static str,
    pub(crate) kind: &'static str,
    pub(crate) status: Status,
    pub(crate) population: Population,
    pub(crate) ping_ms: u32,
    pub(crate) queue: u32,
}

impl Server {
    pub(crate) fn playable(&self) -> bool {
        self.status == Status::Online
    }

    pub(crate) fn ping(&self) -> String {
        if self.status == Status::Online {
            format!("{} ms", self.ping_ms)
        } else {
            "—".to_owned()
        }
    }

    /// One line for the dock and accessible names: where it is and how it answers.
    pub(crate) fn summary(&self) -> String {
        match self.status {
            Status::Online if self.queue > 0 => {
                format!("{} · {} · Queue {}", self.zone, self.ping(), self.queue)
            }
            Status::Online => format!(
                "{} · {} · {}",
                self.zone,
                self.ping(),
                self.population.word()
            ),
            other => format!("{} · {}", self.zone, other.word()),
        }
    }
}

const fn world(
    id: &'static str,
    name: &'static str,
    region: Region,
    zone: &'static str,
    kind: &'static str,
    (status, population, ping_ms, queue): (Status, Population, u32, u32),
) -> Server {
    Server {
        id,
        name,
        region,
        zone,
        kind,
        status,
        population,
        ping_ms,
        queue,
    }
}

pub(crate) const SERVERS: [Server; 12] = [
    world(
        "ashfall",
        "Ashfall",
        Region::Europe,
        "EU Central",
        "Standard",
        (Status::Online, Population::Medium, 38, 0),
    ),
    world(
        "saltmarrow",
        "Saltmarrow",
        Region::Europe,
        "EU Central",
        "Fresh start",
        (Status::Online, Population::High, 41, 0),
    ),
    world(
        "thornhold",
        "Thornhold",
        Region::Europe,
        "EU Central",
        "Standard",
        (Status::Online, Population::Full, 36, 214),
    ),
    world(
        "greywater",
        "Greywater",
        Region::Europe,
        "EU West",
        "Standard",
        (Status::Online, Population::Low, 52, 0),
    ),
    world(
        "lanternfall",
        "Lanternfall",
        Region::Europe,
        "EU West",
        "Fresh start",
        (Status::Online, Population::Medium, 49, 0),
    ),
    world(
        "emberfen",
        "Emberfen",
        Region::Europe,
        "EU West",
        "Standard",
        (Status::Maintenance, Population::Low, 0, 0),
    ),
    world(
        "cindervale",
        "Cindervale",
        Region::Americas,
        "US East",
        "Standard",
        (Status::Online, Population::High, 112, 0),
    ),
    world(
        "hollowmere",
        "Hollowmere",
        Region::Americas,
        "US East",
        "Fresh start",
        (Status::Online, Population::Medium, 118, 0),
    ),
    world(
        "driftwood",
        "Driftwood",
        Region::Americas,
        "US West",
        "Standard",
        (Status::Online, Population::Low, 164, 0),
    ),
    world(
        "ravenreach",
        "Ravenreach",
        Region::Americas,
        "SA East",
        "Standard",
        (Status::Online, Population::Medium, 208, 0),
    ),
    world(
        "tidecaller",
        "Tidecaller",
        Region::AsiaPacific,
        "AP Southeast",
        "Standard",
        (Status::Online, Population::Medium, 286, 0),
    ),
    world(
        "moonharbor",
        "Moonharbor",
        Region::AsiaPacific,
        "AP Southeast",
        "Standard",
        (Status::Offline, Population::Low, 0, 0),
    ),
];

pub(crate) fn server(id: &str) -> Option<&'static Server> {
    SERVERS.iter().find(|server| server.id == id)
}

/// The game client the prototype pretends to manage.
pub(crate) mod game {
    pub(crate) const VERSION: &str = "1.4.2";
    pub(crate) const NEXT_VERSION: &str = "1.4.3";
    pub(crate) const SIZE_GB: f32 = 61.4;
    pub(crate) const PATCH_GB: f32 = 2.3;
    pub(crate) const DOWNLOAD_MB_S: f32 = 42.6;
    pub(crate) const COPY_MB_S: f32 = 380.0;
    pub(crate) const FOLDERS: [&str; 3] =
        [r"D:\Games\Everfall", r"C:\Games\Everfall", r"E:\Everfall"];
    pub(crate) const ORIGINAL: &str = r"C:\Program Files (x86)\Steam\steamapps\common\New World";
    pub(crate) const LAUNCHER_VERSION: &str = "0.2.0";
    pub(crate) const LAUNCHER_NEXT: &str = "0.2.1";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Coast,
    Harbor,
    Storm,
    Chart,
}

#[derive(Debug)]
pub(crate) struct Article {
    pub(crate) kind: &'static str,
    pub(crate) date: &'static str,
    pub(crate) title: &'static str,
    pub(crate) lede: &'static str,
    pub(crate) body: [&'static str; 2],
    pub(crate) art: Art,
}

pub(crate) const NEWS: [Article; 4] = [
    Article {
        kind: "Update notes",
        date: "2026-12-18",
        title: "Update 1.4: the Shattered Coast",
        lede: "A storm-cut coastline opens in the west, with three new settlements and a slower, heavier tide.",
        body: [
            "The coast is charted in layers: the first visit shows only the shoreline, and each expedition your company completes fills in more of the map.",
            "Ships now carry their cargo between settlements on the world clock, so a crossing takes the same time for everyone on the world.",
        ],
        art: Art::Coast,
    },
    Article {
        kind: "Event",
        date: "2026-12-20",
        title: "Weekend expedition: the lantern run",
        lede: "Light the old harbour lanterns before the fog rolls back in. Rewards scale with your company.",
        body: [
            "From Friday 18:00 to Sunday 23:00 in each world's local time, every lantern lit adds to a shared tally.",
            "The run is open to every character from level 20; no sign-up is needed.",
        ],
        art: Art::Harbor,
    },
    Article {
        kind: "Maintenance",
        date: "2026-12-20",
        title: "Emberfen is down for maintenance",
        lede: "Emberfen is offline from 06:00 to 09:00 UTC while its storage moves to new hardware.",
        body: [
            "Characters on Emberfen are safe and keep their progress. Other worlds are not affected.",
            "The world list shows Emberfen as under maintenance until it opens again.",
        ],
        art: Art::Storm,
    },
    Article {
        kind: "Launcher",
        date: "2026-12-19",
        title: "Launcher 0.2: a world list that remembers",
        lede: "Favorite worlds, recent worlds and your last choice now stay put between sessions.",
        body: [
            "The launcher saves your world, your favorites and your recent worlds on this PC, nowhere else.",
            "Updates download in the background while you play, and apply the next time the game is closed.",
        ],
        art: Art::Chart,
    },
];

#[derive(Debug)]
pub(crate) struct Release {
    pub(crate) version: &'static str,
    pub(crate) date: &'static str,
    pub(crate) title: &'static str,
    pub(crate) groups: [(&'static str, [&'static str; 2]); 3],
}

pub(crate) const RELEASES: [Release; 3] = [
    Release {
        version: "1.4.3",
        date: "2026-12-21",
        title: "Tide and lantern fixes",
        groups: [
            (
                "World",
                [
                    "Lantern posts on the Shattered Coast light for the whole company",
                    "The evening tide no longer strands ships at the Saltgate pier",
                ],
            ),
            (
                "Combat",
                [
                    "Heavy attacks keep their stagger when the target is in water",
                    "Shield block no longer drops after a dodge roll",
                ],
            ),
            (
                "Fixes",
                [
                    "Fixed a crash when leaving a settlement during a storm",
                    "Map markers keep their colour after a world change",
                ],
            ),
        ],
    },
    Release {
        version: "1.4.2",
        date: "2026-12-18",
        title: "The Shattered Coast",
        groups: [
            (
                "World",
                [
                    "Three settlements along the Shattered Coast",
                    "Ships move cargo on the world clock",
                ],
            ),
            (
                "Combat",
                [
                    "Spear reach increased by half a step",
                    "Storm weather slows stamina recovery",
                ],
            ),
            (
                "Fixes",
                [
                    "Fixed fishing spots that never refilled",
                    "Fixed missing footsteps on wet stone",
                ],
            ),
        ],
    },
    Release {
        version: "1.4.0",
        date: "2026-11-30",
        title: "Season of Embers",
        groups: [
            (
                "World",
                [
                    "A season track with forty ember ranks",
                    "Night lasts longer in winter regions",
                ],
            ),
            (
                "Combat",
                [
                    "New ember-forged weapon family",
                    "Block meter shown above the stamina bar",
                ],
            ),
            (
                "Fixes",
                [
                    "Faster loading screens on HDD installs",
                    "Fixed audio cutting out after alt-tab",
                ],
            ),
        ],
    },
];

#[derive(Debug)]
pub(crate) struct Character {
    pub(crate) name: &'static str,
    pub(crate) initials: &'static str,
    pub(crate) world: &'static str,
    pub(crate) level: u32,
    pub(crate) last_played: &'static str,
}

pub(crate) const CHARACTERS: [Character; 3] = [
    Character {
        name: "Rowan Vale",
        initials: "RV",
        world: "Ashfall",
        level: 60,
        last_played: "2026-12-18",
    },
    Character {
        name: "Isla Marrow",
        initials: "IM",
        world: "Saltmarrow",
        level: 34,
        last_played: "2026-12-11",
    },
    Character {
        name: "Corin Ashe",
        initials: "CA",
        world: "Greywater",
        level: 12,
        last_played: "2026-10-02",
    },
];
