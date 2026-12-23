// Public roadmap v2 — the ONLY display source (ADR 0002).
// Regenerate platform/web/public/roadmap.json with: node platform/web/scripts/gen-roadmap.mjs
//
// v1 facet inventory (not served): platform/web/src/data/archive/roadmap-v1-inventory.ts
// Work-graph fuel for playable eras — do not re-attach to the landing page.

export type ItemState =
  | "done"
  | "active"
  | "planned"
  | "blocked"
  | "investigating";

export interface RoadmapItem {
  id: string;
  label: string;
  detail: string;
  evidence?: string;
  effort?: "S" | "M" | "L" | "XL";
  dependsOn?: string[];
  state: ItemState;
}

export interface RoadmapGroup {
  id: string;
  title: string;
  phase: string;
  eta: string;
  goal: string;
  progress: number;
  items: RoadmapItem[];
}

export const stateMeta: Record<
  ItemState,
  { label: string; dot: string; text: string; badge: string }
> = {
  done: { label: "DONE", dot: "#27a644", text: "#8a8f98", badge: "text-[#27a644] border-[#27a644]/40" },
  active: { label: "ACTIVE", dot: "#e4f222", text: "#d0d6e0", badge: "text-[#e4f222] border-[#e4f222]/40" },
  investigating: { label: "RESEARCH", dot: "#02b8cc", text: "#d0d6e0", badge: "text-[#02b8cc] border-[#02b8cc]/40" },
  planned: { label: "PLANNED", dot: "#383b3f", text: "#62666d", badge: "text-[#8a8f98] border-[#23252a]" },
  blocked: { label: "BLOCKED", dot: "#eb5757", text: "#62666d", badge: "text-[#eb5757] border-[#eb5757]/40" },
};

/** Eras E0–E5. Facet/content backlog stays in the v1 inventory archive. */
export const roadmapGroups: RoadmapGroup[] = [
  {
    id: "E0",
    title: "E0 · Foundation",
    phase: "Era 0",
    eta: "Active",
    goal: "Authoritative Rust entry, knowledge OS, domain meaning over opaque bytes.",
    progress: 0.4,
    items: [
      {
        id: "E0-1",
        label: "Client enters a world on the lab",
        detail: "The private client can reach a world through the Python measuring rig. That rig replays a capture. It is not the authoritative server.",
        evidence: "docs/adr/0010-rust-authoritative-python-oracle.md; research/findings/",
        effort: "XL",
        state: "active",
      },
      {
        id: "E0-2",
        label: "Knowledge OS",
        detail: "Short STATUS, ontology, nested AGENTS, no legacy public roadmap wall.",
        evidence: "branch refactor/knowledge-os",
        effort: "L",
        state: "active",
      },
      {
        id: "E0-3",
        label: "Domain lift (model vs wire)",
        detail: "Gameplay speaks domain types; each ladder rung maps to an ontology concept.",
        effort: "XL",
        state: "active",
      },
    ],
  },
  {
    id: "E1",
    title: "E1 · Presence & persist",
    phase: "Era 1",
    eta: "Next",
    goal: "Peers see each other; characters survive relog.",
    progress: 0.1,
    items: [
      {
        id: "E1-1",
        label: "Presence codec layouts",
        detail: "Live unmarshal for wires 449/574/391/407/422/106; raise ontology to layout.",
        evidence: "research/atlas/presence-codecs.json",
        effort: "XL",
        state: "active",
      },
      {
        id: "E1-2",
        label: "Authoritative presence egress",
        detail: "Server originates actor state; two bots see each other.",
        dependsOn: ["E1-1"],
        effort: "XL",
        state: "planned",
      },
      {
        id: "E1-3",
        label: "Character persistence",
        detail: "Relog restores the same character aggregate.",
        effort: "L",
        state: "planned",
      },
    ],
  },
  {
    id: "E2",
    title: "E2 · Playable loop",
    phase: "Era 2",
    eta: "After E1",
    goal: "Gather, combat, quests, leveling, dungeons, crafting, PvP basics.",
    progress: 0,
    items: [
      {
        id: "E2-1",
        label: "Gather + inventory + basic PvE",
        detail: "Nodes, loot, bags; authoritative combat outcomes.",
        effort: "XL",
        state: "planned",
      },
      {
        id: "E2-2",
        label: "Quests + leveling",
        detail: "Accept/turn-in and XP from shipped tables.",
        effort: "XL",
        state: "planned",
      },
      {
        id: "E2-3",
        label: "Dungeons + crafting + PvP",
        detail: "Instances, recipes/vendors, flagged combat.",
        effort: "XL",
        state: "planned",
      },
    ],
  },
  {
    id: "E3",
    title: "E3 · Studio ops",
    phase: "Era 3",
    eta: "Parallel after persist",
    goal: "Command bus, live map, privacy API, GM tools.",
    progress: 0,
    items: [
      {
        id: "E3-1",
        label: "opsd + audited commands",
        detail: "Kick/ban/grant with audit-before-apply; Grafana + map feed.",
        effort: "XL",
        state: "planned",
      },
      {
        id: "E3-2",
        label: "Public API + privacy defaults",
        detail: "Read models; default-deny for inventory/stats.",
        effort: "L",
        state: "planned",
      },
    ],
  },
  {
    id: "E4",
    title: "E4 · Ship & scale",
    phase: "Era 4",
    eta: "After playable core",
    goal: "Compose/k8s, launcher, capacity gates, retire Python play path.",
    progress: 0,
    items: [
      {
        id: "E4-1",
        label: "Docker compose clone path",
        detail: "Same binaries as bare ef.py dev.",
        effort: "L",
        state: "planned",
      },
      {
        id: "E4-2",
        label: "Launcher + signed patches",
        detail: "Download/verify/update; web accounts.",
        effort: "XL",
        state: "planned",
      },
      {
        id: "E4-3",
        label: "Capacity gate 2,500 CCU",
        detail: "Harness record on stated hardware.",
        effort: "XL",
        state: "planned",
      },
    ],
  },
  {
    id: "E5",
    title: "E5 · Open & extend",
    phase: "Era 5",
    eta: "After stable foundation",
    goal: "Public GitHub, player landing, client sovereignty, content.",
    progress: 0,
    items: [
      {
        id: "E5-1",
        label: "Open GitHub + CI + agent triage",
        detail: "External PRs; required checks; no unattended high-risk merge.",
        effort: "L",
        state: "planned",
      },
      {
        id: "E5-2",
        label: "Player landing",
        detail: "Privacy-gated profiles; published tick charts.",
        effort: "XL",
        state: "planned",
      },
      {
        id: "E5-3",
        label: "Client sovereignty",
        detail: "No AWS on the play path.",
        effort: "XL",
        state: "planned",
      },
    ],
  },
];

export const totalItems = roadmapGroups.reduce((a, g) => a + g.items.length, 0);
export const doneItems = roadmapGroups.reduce(
  (a, g) => a + g.items.filter((i) => i.state === "done").length,
  0,
);
export const activeItems = roadmapGroups.reduce(
  (a, g) => a + g.items.filter((i) => i.state === "active").length,
  0,
);
export const investigatingItems = roadmapGroups.reduce(
  (a, g) => a + g.items.filter((i) => i.state === "investigating").length,
  0,
);
