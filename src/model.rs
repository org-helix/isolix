//! The diagram: blocks, links, zones and floor texts on an integer grid.
//! Every element has an id unique across all kinds, so a selection is just a set of ids.

use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Id = u32;

/// Largest distance from the origin, in cells: keeps a hand-edited file drawable.
pub const LIMIT: i32 = 500;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    Service,
    Server,
    Database,
    Storage,
    Function,
    Gateway,
    Balancer,
    Queue,
    Container,
    Cloud,
    User,
    Shield,
    Sensor,
    Pipeline,
    Monitor,
    Mobile,
}

impl Kind {
    pub const ALL: [Kind; 16] = [
        Kind::Service,
        Kind::Server,
        Kind::Database,
        Kind::Storage,
        Kind::Function,
        Kind::Gateway,
        Kind::Balancer,
        Kind::Queue,
        Kind::Container,
        Kind::Cloud,
        Kind::User,
        Kind::Shield,
        Kind::Sensor,
        Kind::Pipeline,
        Kind::Monitor,
        Kind::Mobile,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Service => tr("Service", "Service"),
            Kind::Server => tr("Serveur", "Server"),
            Kind::Database => tr("Base de données", "Database"),
            Kind::Storage => tr("Stockage", "Storage"),
            Kind::Function => tr("Fonction", "Function"),
            Kind::Gateway => tr("Passerelle API", "API gateway"),
            Kind::Balancer => tr("Répartiteur", "Load balancer"),
            Kind::Queue => tr("File de messages", "Message queue"),
            Kind::Container => tr("Conteneur", "Container"),
            Kind::Cloud => tr("Nuage", "Cloud"),
            Kind::User => tr("Utilisateur", "User"),
            Kind::Shield => tr("Authentification", "Authentication"),
            Kind::Sensor => tr("Capteur", "Sensor"),
            Kind::Pipeline => tr("Pipeline", "Pipeline"),
            Kind::Monitor => tr("Supervision", "Monitoring"),
            Kind::Mobile => tr("Mobile", "Mobile"),
        }
    }

    pub fn default_tint(self) -> Tint {
        match self {
            Kind::Service | Kind::Mobile => Tint::Blue,
            Kind::Server | Kind::Monitor => Tint::Slate,
            Kind::Database | Kind::Storage => Tint::Teal,
            Kind::Function | Kind::Queue => Tint::Amber,
            Kind::Gateway | Kind::Balancer => Tint::Plum,
            Kind::Container | Kind::Cloud => Tint::Blue,
            Kind::User => Tint::Ink,
            Kind::Shield => Tint::Red,
            Kind::Sensor | Kind::Pipeline => Tint::Sage,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tint {
    Red,
    Amber,
    Sage,
    Teal,
    Blue,
    Plum,
    Slate,
    Ink,
}

impl Tint {
    pub const ALL: [Tint; 8] = [
        Tint::Red,
        Tint::Amber,
        Tint::Sage,
        Tint::Teal,
        Tint::Blue,
        Tint::Plum,
        Tint::Slate,
        Tint::Ink,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tint::Red => tr("Rouge", "Red"),
            Tint::Amber => tr("Ambre", "Amber"),
            Tint::Sage => tr("Sauge", "Sage"),
            Tint::Teal => tr("Sarcelle", "Teal"),
            Tint::Blue => tr("Bleu", "Blue"),
            Tint::Plum => tr("Prune", "Plum"),
            Tint::Slate => tr("Ardoise", "Slate"),
            Tint::Ink => tr("Encre", "Ink"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Node {
    pub id: Id,
    pub kind: Kind,
    /// Top corner of the footprint.
    pub cell: [i32; 2],
    /// The footprint is `size` × `size` cells (1 to 3).
    pub size: u8,
    pub label: String,
    pub tint: Tint,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Arrows {
    None,
    #[default]
    End,
    Both,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Link {
    pub id: Id,
    pub from: Id,
    pub to: Id,
    pub dashed: bool,
    pub arrows: Arrows,
    pub label: String,
    /// The route leaves along the second axis instead of the first.
    pub flip: bool,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub id: Id,
    pub cell: [i32; 2],
    pub size: [i32; 2],
    pub label: String,
    pub tint: Tint,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Text {
    pub id: Id,
    pub cell: [i32; 2],
    pub text: String,
    /// 1 (small) to 3 (title).
    pub size: u8,
    /// Written along the second axis.
    pub turned: bool,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Diagram {
    next_id: Id,
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub zones: Vec<Zone>,
    pub texts: Vec<Text>,
}

fn shifted(cell: [i32; 2], d: [i32; 2]) -> [i32; 2] {
    [
        cell[0].saturating_add(d[0]).clamp(-LIMIT, LIMIT),
        cell[1].saturating_add(d[1]).clamp(-LIMIT, LIMIT),
    ]
}

/// `cell` moved by `d`, or `None` when that leaves the grid.
fn moved(cell: [i32; 2], d: [i32; 2]) -> Option<[i32; 2]> {
    let to = [cell[0].checked_add(d[0])?, cell[1].checked_add(d[1])?];
    to.iter()
        .all(|v| (-LIMIT..=LIMIT).contains(v))
        .then_some(to)
}

fn overlap(a: [i32; 2], sa: u8, b: [i32; 2], sb: u8) -> bool {
    let (sa, sb) = (i32::from(sa), i32::from(sb));
    a[0] < b[0] + sb && b[0] < a[0] + sa && a[1] < b[1] + sb && b[1] < a[1] + sa
}

impl Diagram {
    fn fresh(&mut self) -> Id {
        self.next_id += 1;
        self.next_id
    }

    pub fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// No block covers any cell of this footprint.
    pub fn is_free(&self, cell: [i32; 2], size: u8) -> bool {
        !self
            .nodes
            .iter()
            .any(|n| overlap(cell, size, n.cell, n.size))
    }

    /// The free 1 × 1 cell closest to `cell`.
    pub fn free_near(&self, cell: [i32; 2]) -> [i32; 2] {
        for r in 0..=LIMIT {
            for dy in -r..=r {
                for dx in -r..=r {
                    let c = shifted(cell, [dx, dy]);
                    if dx.abs().max(dy.abs()) == r && self.is_free(c, 1) {
                        return c;
                    }
                }
            }
        }
        cell
    }

    pub fn add_node(&mut self, kind: Kind, cell: [i32; 2]) -> Option<Id> {
        let cell = shifted(cell, [0, 0]);
        if !self.is_free(cell, 1) {
            return None;
        }
        let id = self.fresh();
        self.nodes.push(Node {
            id,
            kind,
            cell,
            size: 1,
            label: kind.name().to_owned(),
            tint: kind.default_tint(),
        });
        Some(id)
    }

    /// Links two different blocks that are not linked yet.
    pub fn connect(&mut self, from: Id, to: Id) -> Option<Id> {
        let linked = self
            .links
            .iter()
            .any(|l| (l.from, l.to) == (from, to) || (l.from, l.to) == (to, from));
        if from == to || linked || self.node(from).is_none() || self.node(to).is_none() {
            return None;
        }
        let id = self.fresh();
        self.links.push(Link {
            id,
            from,
            to,
            dashed: false,
            arrows: Arrows::End,
            label: String::new(),
            flip: false,
        });
        Some(id)
    }

    pub fn add_zone(&mut self, a: [i32; 2], b: [i32; 2]) -> Id {
        let (a, b) = (shifted(a, [0, 0]), shifted(b, [0, 0]));
        let id = self.fresh();
        self.zones.push(Zone {
            id,
            cell: [a[0].min(b[0]), a[1].min(b[1])],
            size: [(a[0] - b[0]).abs() + 1, (a[1] - b[1]).abs() + 1],
            label: tr("Zone", "Zone").to_owned(),
            tint: Tint::Blue,
        });
        id
    }

    pub fn add_text(&mut self, cell: [i32; 2]) -> Id {
        let id = self.fresh();
        self.texts.push(Text {
            id,
            cell: shifted(cell, [0, 0]),
            text: tr("Titre", "Title").to_owned(),
            size: 2,
            turned: false,
        });
        id
    }

    pub fn all_ids(&self) -> BTreeSet<Id> {
        let nodes = self.nodes.iter().map(|n| n.id);
        let links = self.links.iter().map(|l| l.id);
        let zones = self.zones.iter().map(|z| z.id);
        let texts = self.texts.iter().map(|t| t.id);
        nodes.chain(links).chain(zones).chain(texts).collect()
    }

    /// Removes the elements, and the links of the removed blocks.
    pub fn remove(&mut self, ids: &BTreeSet<Id>) {
        self.nodes.retain(|n| !ids.contains(&n.id));
        self.zones.retain(|z| !ids.contains(&z.id));
        self.texts.retain(|t| !ids.contains(&t.id));
        let nodes: BTreeSet<Id> = self.nodes.iter().map(|n| n.id).collect();
        self.links
            .retain(|l| !ids.contains(&l.id) && nodes.contains(&l.from) && nodes.contains(&l.to));
    }

    /// Moves the elements by `d` cells. Nothing moves if a block would land on another one,
    /// or if anything would leave the grid (clamping one element would squash the group).
    pub fn shift(&mut self, ids: &BTreeSet<Id>, d: [i32; 2]) -> bool {
        let nodes = self.nodes.iter().filter(|n| ids.contains(&n.id));
        let zones = self.zones.iter().filter(|z| ids.contains(&z.id));
        let texts = self.texts.iter().filter(|t| ids.contains(&t.id));
        let cells = nodes.clone().map(|n| n.cell);
        let cells = cells
            .chain(zones.map(|z| z.cell))
            .chain(texts.map(|t| t.cell));
        let off_grid = cells.into_iter().any(|c| moved(c, d).is_none());
        let blocked = off_grid
            || nodes.into_iter().any(|n| {
                let to = moved(n.cell, d).unwrap_or(n.cell);
                self.nodes
                    .iter()
                    .filter(|o| !ids.contains(&o.id))
                    .any(|o| overlap(to, n.size, o.cell, o.size))
            });
        if blocked {
            return false;
        }
        let step = |cell: &mut [i32; 2]| *cell = moved(*cell, d).unwrap_or(*cell);
        self.nodes
            .iter_mut()
            .filter(|n| ids.contains(&n.id))
            .for_each(|n| step(&mut n.cell));
        self.zones
            .iter_mut()
            .filter(|z| ids.contains(&z.id))
            .for_each(|z| step(&mut z.cell));
        self.texts
            .iter_mut()
            .filter(|t| ids.contains(&t.id))
            .for_each(|t| step(&mut t.cell));
        true
    }

    /// The selected elements as a diagram of their own, with the links between them.
    pub fn subset(&self, ids: &BTreeSet<Id>) -> Diagram {
        let nodes: Vec<Node> = self
            .nodes
            .iter()
            .filter(|n| ids.contains(&n.id))
            .cloned()
            .collect();
        let kept: BTreeSet<Id> = nodes.iter().map(|n| n.id).collect();
        Diagram {
            next_id: self.next_id,
            links: self
                .links
                .iter()
                .filter(|l| kept.contains(&l.from) && kept.contains(&l.to))
                .cloned()
                .collect(),
            zones: self
                .zones
                .iter()
                .filter(|z| ids.contains(&z.id))
                .cloned()
                .collect(),
            texts: self
                .texts
                .iter()
                .filter(|t| ids.contains(&t.id))
                .cloned()
                .collect(),
            nodes,
        }
    }

    /// Adds a copy of `other` with new ids, moved until its blocks sit on free cells.
    pub fn paste(&mut self, other: &Diagram) -> BTreeSet<Id> {
        let free = |d: &Diagram, o: i32| {
            other
                .nodes
                .iter()
                .all(|n| d.is_free(shifted(n.cell, [o, o]), n.size))
        };
        let offset = (1..=LIMIT).find(|&o| free(self, o)).unwrap_or(1);
        let d = [offset, offset];
        let mut map = BTreeMap::new();
        let mut added = BTreeSet::new();
        for n in &other.nodes {
            let id = self.fresh();
            map.insert(n.id, id);
            added.insert(id);
            self.nodes.push(Node {
                id,
                cell: shifted(n.cell, d),
                ..n.clone()
            });
        }
        for l in &other.links {
            if let (Some(&from), Some(&to)) = (map.get(&l.from), map.get(&l.to)) {
                let id = self.fresh();
                added.insert(id);
                self.links.push(Link {
                    id,
                    from,
                    to,
                    ..l.clone()
                });
            }
        }
        for z in &other.zones {
            let id = self.fresh();
            added.insert(id);
            self.zones.push(Zone {
                id,
                cell: shifted(z.cell, d),
                ..z.clone()
            });
        }
        for t in &other.texts {
            let id = self.fresh();
            added.insert(id);
            self.texts.push(Text {
                id,
                cell: shifted(t.cell, d),
                ..t.clone()
            });
        }
        added
    }

    /// Rejects files that would break the editor: ids, references and sizes.
    pub fn validate(&self) -> Result<(), String> {
        let count = self.nodes.len() + self.links.len() + self.zones.len() + self.texts.len();
        let ids = self.all_ids();
        let in_grid = |c: [i32; 2]| c.iter().all(|v| (-LIMIT..=LIMIT).contains(v));
        let sound = ids.len() == count
            && ids.iter().all(|&i| i <= self.next_id)
            && self.next_id < u32::MAX / 2
            && self
                .nodes
                .iter()
                .all(|n| in_grid(n.cell) && (1..=3).contains(&n.size))
            && self.links.iter().all(|l| {
                l.from != l.to && self.node(l.from).is_some() && self.node(l.to).is_some()
            })
            && self
                .zones
                .iter()
                .all(|z| in_grid(z.cell) && z.size.iter().all(|v| (1..=2 * LIMIT + 1).contains(v)))
            && self
                .texts
                .iter()
                .all(|t| in_grid(t.cell) && (1..=3).contains(&t.size));
        if sound {
            Ok(())
        } else {
            Err(tr(
                "Le schéma contient des valeurs incohérentes.",
                "The diagram holds inconsistent values.",
            )
            .into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_do_not_overlap_and_links_follow_removal() {
        let mut d = Diagram::default();
        let a = d.add_node(Kind::Server, [0, 0]).unwrap();
        assert!(d.add_node(Kind::Server, [0, 0]).is_none());
        let b = d.add_node(Kind::Database, [2, 0]).unwrap();
        assert!(d.connect(a, b).is_some());
        assert!(d.connect(b, a).is_none());
        assert!(!d.shift(&[a].into(), [2, 0]));
        assert!(d.shift(&[a, b].into(), [2, 0]));
        d.remove(&[b].into());
        assert!(d.links.is_empty());
        assert!(d.validate().is_ok());
    }

    #[test]
    fn a_group_at_the_edge_does_not_move_at_all() {
        let mut d = Diagram::default();
        let a = d.add_node(Kind::Server, [LIMIT - 1, 0]).unwrap();
        let b = d.add_node(Kind::Server, [LIMIT, 0]).unwrap();
        assert!(!d.shift(&[a, b].into(), [1, 0]));
        assert_eq!(d.node(a).unwrap().cell, [LIMIT - 1, 0]);
        assert!(d.shift(&[a, b].into(), [-1, 0]));
    }

    #[test]
    fn a_large_diagram_stays_valid() {
        let mut d = Diagram::default();
        for i in 0..6000 {
            d.add_text([i % 100, i / 100]);
        }
        assert!(d.validate().is_ok());
    }

    #[test]
    fn paste_gives_new_ids_on_free_cells() {
        let mut d = Diagram::default();
        let a = d.add_node(Kind::Server, [0, 0]).unwrap();
        let b = d.add_node(Kind::Server, [1, 1]).unwrap();
        d.connect(a, b);
        let copy = d.subset(&d.all_ids());
        let added = d.paste(&copy);
        assert_eq!(added.len(), 3);
        assert_eq!(d.nodes.len(), 4);
        assert!(d.validate().is_ok());
    }
}
