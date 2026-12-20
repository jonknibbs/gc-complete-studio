# Depth

In a top-down game, what stands lower on the screen is nearer. A character whose feet are
above a tree's trunk is behind the tree, and one whose feet are below it is in front. The
studio draws your scenes that way, in the editor and on the console alike.

## Characters

In **Top-down** and **Point and click** scenes, the player and the actors are drawn in order
of their feet (the bottom of each one's hitbox), every frame. So someone walking up past a
villager goes behind them, and in front again on the way back down.

An actor's **Depth**, in its settings, can change that:

| Depth | Drawn |
|---|---|
| By its feet | in front of what stands higher on the screen, behind what stands lower (the default) |
| Behind everything | under every other character: a rug, a shadow, a pressure plate |
| In front of everything | over every other character and the scenery: a bird, a cloud |

**Platformer** and **Shoot-'em-up** scenes don't sort by feet: there an actor's Depth is
**In order** (the order the scene lists them), **Behind everything** or **In front of
everything**. An animated area has a Depth too.

## Scenery in front of characters

A background is one picture, so on its own everything in it is behind the characters. To have
the hero walk behind a tree, a table or a house, make that part of the picture **stand in
front**:

- **A layer.** In the background's Layers list, choose the layer, then its **Stands**:
  **Background only** (the default), **In front of characters**, or **Always in front**. In
  front of characters, each piece of the layer stands on its own: each stamp on a stamp layer,
  or each patch of touching pixels on a picture layer. **Always in front** puts the whole layer
  over every character wherever they stand: a ceiling, a frame, the leaves overhead in a
  side-view scene.
- **A prop.** Tick **Stands in front of characters** in the prop's settings. Only still props
  can (an animated prop is drawn as an animated area, behind the characters).

Put the trees, tables, pillars and roofs on a layer that stands in front, and the ground,
rugs, paths and what hangs on walls on the layers below. The library's top-down backgrounds
come that way.

### Foot lines

Each piece of scenery in front has a **foot line**: the y where it meets the ground. A
character whose feet are above it is behind the piece; at it or below, in front. It's the
piece's bottom unless you move it.

In a scene, the stack button above the picture, **Show depth**, tints what stands in front
and draws each foot line as a dashed amber line. With the **Select** tool, drag a foot line up
or down: a tree's to the middle of its trunk, say, so the hero can stand right against it.
A prop's foot line is also its **Foot line y** setting, and **Its bottom** puts it back.
Foot lines move with their prop, stamp or layer.

Scenery in front is drawn over each character it covers, and the text box, the HUD and menus
are drawn over everything.

## What it costs

A scene with nothing in front costs exactly what it did. Each piece of scenery in front is
one picture of up to 128 pixels each way (a bigger one is cut in two), or two pictures if it
uses all four shades. Pieces with the same foot line close together are joined.

- At most **17** such pictures can be on the screen at once. The build says which scene has
  more: move a piece behind the characters (onto a layer that doesn't stand in front), or
  make the pieces fewer.
- Drawing them over the characters takes time each frame. The **Depth** meter shows the most
  pictures any scene has on the screen at once, and about how much of a frame drawing them can
  take there. Past 30% the build warns: the game may slow down in that scene with many
  characters under the scenery.

See [Limits](limits.md) for the rest of the numbers.
