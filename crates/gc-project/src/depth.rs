//! Depth (phase 30): the order the engine draws a scene's actors in, worked out as
//! `engine/engine.s` `depth_sort` does, so the scene's canvas draws them the same way. In
//! top-down and point-and-click scenes the one whose feet (its hitbox's bottom) are lower on
//! the screen is in front; in platformers and shoot-'em-ups, slot order. An actor's `depth`
//! of `behind` or `front` puts it under or over all the others; animated areas are behind
//! unless they say otherwise. Ties go to the lower slot.

use serde_json::Value;

/// An actor's or area's `depth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    Feet,
    Behind,
    Front,
}

impl Depth {
    /// `v["depth"]`, or `default` when it's left out or not one of the three.
    pub fn of(v: &Value, default: Depth) -> Depth {
        match v["depth"].as_str() {
            Some("feet") => Depth::Feet,
            Some("behind") => Depth::Behind,
            Some("front") => Depth::Front,
            _ => default,
        }
    }
}

/// Whether a scene of type `kind` sorts its by-feet actors by their feet.
pub fn by_feet(kind: &str) -> bool {
    matches!(kind, "topdown" | "pointclick")
}

/// The engine's sort key for the actor in `slot` (0-15) whose hitbox's bottom is at `feet`
/// (world pixels): a lower key is drawn first, so drawn under.
pub fn key(depth: Depth, by_feet: bool, feet: i64, slot: usize) -> u16 {
    let above = match depth {
        Depth::Behind => 0,
        Depth::Front => 0xFFF,
        Depth::Feet if by_feet => feet.clamp(1, 0xFFE) as u16,
        Depth::Feet => 0x800,
    };
    (above << 4) | (slot as u16 & 15)
}

/// The bottom of a sprite's hitbox for an actor whose origin is at `y`.
pub fn feet(sprite: &Value, y: i64) -> i64 {
    let h = &sprite["hitbox"];
    y + h["y"].as_i64().unwrap_or(0) + h["h"].as_i64().unwrap_or(1)
}

/// What the scene's canvas draws as the engine draws its actors.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Drawn {
    /// The player, where the game starts (the start scene's slot 0).
    Start,
    Actor(String),
    Collectable(String),
    Object(String),
    /// An animated area, by its place in `areas::of_scene` (the background's, then the
    /// scene's own).
    Area(usize),
    /// An animated prop (an area too, after the others).
    Prop(String),
}

/// The player at the start (when `start`), the scene's actors and collectables, its animated
/// areas and animated props, and the objects that start in it, in the order the engine draws
/// them: the player in slot 0, then the actors, collectables, areas and animated props in the
/// order they are listed, and the objects from the top slot down (`engine/save.s`,
/// `ob_slot`).
pub fn order(p: &crate::project::Project, scene_id: &str, scene: &Value, start: bool) -> Vec<Drawn> {
    keyed(p, scene_id, scene, start).into_iter().map(|(_, d)| d).collect()
}

/// `order`, each with its sort key (a piece of scenery in front with a higher key covers it).
pub fn keyed(p: &crate::project::Project, scene_id: &str, scene: &Value, start: bool) -> Vec<(u16, Drawn)> {
    let pj = crate::model::project_json(p);
    let sprites = crate::model::sprites(p);
    let by_feet = by_feet(scene["type"].as_str().unwrap_or(""));
    let key = |sprite: &str, y: &Value, depth: Depth, slot: usize| {
        let feet = sprites.iter().find(|s| s["id"] == sprite).map_or(0, |s| feet(s, y.as_i64().unwrap_or(0)));
        key(depth, by_feet, feet, slot)
    };
    let mut items: Vec<(u16, Drawn)> = vec![];
    if start && scene["type"] != "pointclick" {
        items.push((key(pj["player"]["sprite"].as_str().unwrap_or(""), &pj["start"]["y"], Depth::Feet, 0), Drawn::Start));
    }
    let mut slot = 1;
    for (id, a) in scene["actors"].as_object().into_iter().flatten() {
        items.push((key(a["sprite"].as_str().unwrap_or(""), &a["y"], Depth::of(a, Depth::Feet), slot), Drawn::Actor(id.clone())));
        slot += 1;
    }
    for (id, c) in crate::collectables::placed(scene) {
        let sprite = crate::collectables::kind(p, c["kind"].as_str().unwrap_or("")).and_then(|k| k["sprite"].as_str().map(str::to_owned)).unwrap_or_default();
        items.push((key(&sprite, &c["y"], Depth::Feet, slot), Drawn::Collectable(id)));
        slot += 1;
    }
    for (i, a) in crate::areas::of_scene(p, scene).into_iter().enumerate() {
        items.push((key(&a.sprite, &Value::from(a.y), a.depth, slot), Drawn::Area(i)));
        slot += 1;
    }
    for pr in crate::props::list(scene) {
        let Some(s) = sprites.iter().find(|s| s["id"] == pr["sprite"]) else { continue };
        if crate::props::animated(s, &pr) {
            items.push((crate::depth::key(Depth::Behind, by_feet, 0, slot), Drawn::Prop(pr["id"].as_str().unwrap_or("").to_owned())));
            slot += 1;
        }
    }
    for (n, (id, o)) in crate::objects::in_scene(p, scene_id).into_iter().enumerate() {
        items.push((key(o["sprite"].as_str().unwrap_or(""), &o["y"], Depth::Feet, 15usize.saturating_sub(n)), Drawn::Object(id)));
    }
    items.sort_by_key(|(k, _)| *k);
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_order_as_the_engine_does() {
        // Lower feet in front, whatever the slots.
        assert!(key(Depth::Feet, true, 90, 1) > key(Depth::Feet, true, 80, 2));
        // The same feet: the lower slot first.
        assert!(key(Depth::Feet, true, 80, 1) < key(Depth::Feet, true, 80, 2));
        // Behind under everything, front over everything.
        assert!(key(Depth::Behind, true, 4000, 15) < key(Depth::Feet, true, 1, 0));
        assert!(key(Depth::Front, true, 1, 0) > key(Depth::Feet, true, 4094, 15));
        // Slot order where the scene doesn't sort by feet.
        assert!(key(Depth::Feet, false, 90, 1) < key(Depth::Feet, false, 10, 2));
        assert!(key(Depth::Behind, false, 90, 3) < key(Depth::Feet, false, 10, 2));
        assert_eq!(Depth::of(&serde_json::json!({ "depth": "front" }), Depth::Feet), Depth::Front);
        assert_eq!(Depth::of(&serde_json::json!({}), Depth::Behind), Depth::Behind);
    }
}
