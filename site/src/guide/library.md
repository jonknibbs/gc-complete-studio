# The library

The studio comes with a library of art, music and ready-made pieces for your games. The art
is drawn for the Game.com's screen and its four shades, the music written for its three
sound channels:

- characters, enemies, objects, collectables and effects;
- [particle effects](particles.md): sparks, smoke, dust, rain, snow and more;
- backgrounds, and scenes built on them;
- sets of stamps to paint backgrounds with;
- actors that come with their scripts, such as a shopkeeper and a locked door with its key;
- music: seven tunes that loop (an overworld, a dungeon, a boss, two towns, a title screen
  and a space shooter) and two short ones that play once, for winning and for game over;
- sound effects: 28 of them, for jumping and landing, coins and keys, lasers, hits and
  explosions, doors, menus and text.

Every piece is free to use however you like, in any game, sold or not. The library is
CC0, so you don't even need to credit it (the licence and credits are in the download's
`licences` folder).

## The Library view

**Library**, in the sidebar, shows the whole library as cards. **Search the library**
finds things by name. The headings at the left (Characters, Enemies, Backgrounds, Scene
templates, Actors and the rest) show one kind at a time. Click a card to see it large,
with what it brings with it and what it costs. From there:

- **Add to game** copies it into your game (Undo takes it out again). If your game already
  has it on the shelf, that copy is added instead.
- **Add and place in** the scene you last had open puts it straight into that scene as an
  actor, or **Place in** for one of the library's actors.
- **Put on the shelf** copies it into your game's folder without adding it to the game:
  see [The shelf](#the-shelf).

You don't always need the Library view: the **+** beside each kind in the sidebar shows
the library's pieces of that kind under its form, and **New game...** can start from the
library (see [Starting a game](editor.md#starting-a-game)).

## The shelf

Something **on the shelf** is in your game's folder but not in the game. It's listed with
the rest of its kind, marked with a box. It costs nothing: the cart and the budget bar are
exactly as if it weren't there. A new game made from the library puts the rest of that
kind of game's art on the shelf, ready to use, and an imported picture lands there too.

- To use something on the shelf, just use it: choose it as an actor's sprite or a scene's
  background, or right-click it and choose **Add to game**.
- To shelve something you aren't using, right-click it and choose **Take out of game**. Its
  files are kept, with every change you made, and **Add to game** brings it back just as it
  was. Something that's still in use can't be taken out; the editor says where it's used.
- A shelved thing that a scene or script still names shows up in the problems panel, with a
  button that adds it back.

A shelved scene is dimmed in the World view and marked *on the shelf*, and its settings say
so, with an **Add to game** button. When something you do brings a shelved thing into the
game (a door to a shelved scene, say), a note at the bottom says so.

## Props

A **prop** is a picture from the library (or one of your sprites) put on a scene's
background: a tree, a rock, a barrel. Props cost no actor slots, and one can add walls
where it stands. Choose **Props** (R) in the scene editor and click a picture, then the
scene. See [Props](scenes.md#props).

## Stamps and terrains

When you're drawing a background, the **Stamp**, **Pattern fill** and **Pattern brush**
tools have the library's stamps beside the picture, by set:

- **Outdoors**: grass, flowers, paths, water, fences, trees and bushes.
- **Houses**: roofs, eaves, walls, doors and windows.
- **Platformer**: grassy ground, dirt, ledges and a bridge.
- **Indoors**, **Dungeon**, **Cave** and **Castle** sets.
- **Objects**: a tree, a bush, a rock, a sign and more.

The **Terrain brush** paints the library's terrains, each fitting its edges and corners as
you paint: a dirt path, a cobbled path, a pond, a hedge and a ploughed field outdoors, a rock
face in caves, a pit in dungeons, a rug indoors and a carpet runner in castles. A library stamp needs no adding: painting
with it copies it into your game. Stamps can bring walls into the scene too (water, rock,
hedges and pits are solid). See [Stamps](art.md#drawing) in Pictures and animation.

## My library

Your own pieces can go in the library too, to use in every game you make. Right-click a
sprite, background, particle effect, song or sound and choose **Save to My library**. It then shows:

- first under that kind's **+**, marked "in My library";
- in the Library view, under the **My library** heading.

Click its card to add a copy to the game you're in. A song's card has a **Play** button, so
you can hear it first.

Change it and save it again, and other games that have the older copy mark it: **Update
from My library** in its menu brings the change in.

### Making things for My library, without a game

To build up a collection of art and sound to use later, make it straight into My library. In
the Library view, **+ New** (beside the folder) makes a sprite, a background, a song or a
sound effect. It opens in a window of its own: the **My library** window, with the usual
editors, and a banner across the top. A New sprite or New background can start from a
picture, with **Import a picture instead...**.

Draw it, then press **Save to My library** in the banner (or Ctrl+S). It's in My library at
once, and the game in your first window shows it next time you click there. The game itself
isn't changed. The banner's **+ New** makes another in the same window, and Save saves them
all.

To change something already in My library, open its card in the Library view and press
**Edit in My library**. It opens in a My library window; saving it there makes a new
version, and games that have the older copy can update it.

Scripts, scenes and actors can be saved too: **Save to My library** in a script's or a
scene's menu, or the books button at the top of an actor's inspector. What they use is
saved with them: sprites, sounds, backgrounds and the scripts they call. Adding one to
another game brings all of that along. If it uses variables, a window asks what each should
be: one of your game's own (one with the same name is chosen for you), or a new one. It
plays in the new game just as it did in the old one.

Stamps go in too: **Save to My library** beside one of your stamps puts it under **My
library · My stamps**.

My library is a folder on your computer. The Library view shows where it is, and **Choose
folder...** keeps it somewhere else, such as a folder that syncs between computers.
