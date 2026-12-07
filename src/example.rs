//! The built-in example: a small connected-bin application.

use crate::i18n::tr;
use crate::model::{Diagram, Kind};

pub fn build() -> Diagram {
    let mut d = Diagram::default();
    let mut node = |kind, cell, label: &str| {
        let id = d.add_node(kind, cell).expect("example cells are distinct");
        if let Some(n) = d.nodes.last_mut() {
            n.label = label.to_owned();
        }
        id
    };
    let sensor = node(Kind::Sensor, [0, 6], tr("Capteur", "Sensor"));
    let broker = node(Kind::Cloud, [0, 3], "IoT Core");
    let rule = node(Kind::Queue, [0, 0], tr("Règle", "Rule"));
    let database = node(Kind::Database, [5, 0], tr("Base", "Database"));
    let function = node(Kind::Function, [5, 3], tr("Fonction", "Function"));
    let gateway = node(Kind::Gateway, [5, 6], "API");
    let user = node(Kind::User, [8, 8], tr("Utilisateur", "User"));
    let site = node(Kind::Storage, [8, 5], tr("Site web", "Website"));
    let auth = node(Kind::Shield, [11, 8], tr("Connexion", "Sign-in"));
    let pipeline = node(Kind::Pipeline, [11, 5], "CI / CD");
    for (from, to) in [
        (sensor, broker),
        (broker, rule),
        (rule, database),
        (function, database),
        (gateway, function),
        (user, gateway),
        (user, site),
        (user, auth),
    ] {
        d.connect(from, to);
    }
    if let Some(id) = d.connect(pipeline, site)
        && let Some(l) = d.links.iter_mut().find(|l| l.id == id)
    {
        l.dashed = true;
    }
    let zone = d.add_zone([4, -1], [6, 7]);
    if let Some(z) = d.zones.iter_mut().find(|z| z.id == zone) {
        z.label = tr("Application", "Application").to_owned();
    }
    let title = d.add_text([10, 1]);
    if let Some(t) = d.texts.iter_mut().find(|t| t.id == title) {
        t.text = "ThingsBin · Web & IoT".to_owned();
        t.size = 3;
        t.turned = true;
    }
    d
}
