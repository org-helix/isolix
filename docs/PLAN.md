# isolix : plan

Dessiner des schémas d'architecture en vue isométrique (volumes posés sur une grille),
en application native Linux, Windows et macOS. Hors ligne, sans compte, GPL-3.0.

## Principes

- Mêmes choix que les autres applis Helix : Rust 2024, eframe/egui, palette Helix,
  Bricolage Grotesque et Geist, français et anglais, barre de titre dessinée par l'appli.
- **Une seule géométrie** : le modèle est transformé en une liste de formes 2D
  (`scene.rs`), que l'écran et l'export SVG/PNG consomment tous les deux.
  Ce qu'on exporte est ce qu'on voit.
- Volumes génériques (serveur, base, stockage, fonction…) avec une icône Lucide :
  **aucun logo de marque** (règle Helix, et les icônes AWS ne sont pas libres de droits ici).

## Modules

| Fichier | Rôle |
|---|---|
| `model.rs` | Schéma : blocs, liens, zones, textes au sol |
| `iso.rs` | Projection isométrique / vue de dessus, et son inverse |
| `scene.rs` | Modèle → polygones, traits, textes |
| `shapes.rs` | Les volumes 3D du catalogue |
| `canvas.rs` | Dessin à l'écran, souris, sélection |
| `app.rs`, `panels.rs` | Menus, raccourcis, bibliothèque, propriétés |
| `export.rs` | SVG et PNG |
| `io.rs`, `history.rs` | Fichiers `.isolix` (JSON), annuler/rétablir |
| `theme.rs`, `titlebar.rs`, `i18n.rs` | Repris de netlix |

## MVP (v0.1.0)

- Bibliothèque de volumes avec recherche, placement aimanté à la grille
- Sélection simple et multiple, déplacement, duplication, copier/coller, suppression
- Liens suivant les axes de la grille : plein ou pointillé, flèches, libellé
- Zones (réseau, groupe) et textes couchés sur le sol
- Propriétés : nom, couleur, taille
- Vue isométrique ou vue de dessus
- Annuler / rétablir, enregistrer / ouvrir, export SVG et PNG
- Thème sombre ou clair, FR / EN, un exemple intégré

## Après le MVP

Import d'images/icônes personnelles, calques, groupes, liens à points de passage libres,
animations de flux, export PDF, signature des installateurs.
