# Scenes

A **scene** is one place in your game: a room, a level, a title screen. Each has a picture
(its background), walls, the characters in it, and areas that do things when the player
walks in.

## The World view

**World**, in the list on the left, shows every scene at once, with an arrow from each door
to where it leads. Scenes holding [levels](#levels) are labelled with their numbers, and gold
arrows go from each level to the next, then (fainter) from the last to where the game goes
after it. Drag scenes around to arrange them; it's only for you, and doesn't change the game.
Click a scene to open it. **+ Scene** makes a new one: give it a name and pick its picture
(you can change it later in the scene's settings).

## Title cards, intermission cards, menu screens and game over

**+ Scene** can start a scene as one of these cards instead of a room. Each is a
**Point and click** scene (no player) with its script ready, in **At the start**, to change
as you like:

| Card | Its script |
|---|---|
| Title card | **Print text** puts the game's name on row 3, PRESS A blinks on row 10, and A goes to level 1 (always the first, even after a game over or Quit to title). Tick **The game starts here** to make it the start. Add events above **Repeat forever**: it never ends, so nothing after it runs |
| Intermission card | Prints LEVEL and the number of the level coming, waits two seconds, and goes to it. Have each level end by going to this card, so one card serves every level |
| Menu screen | A **Menu** of New game (level 1), Continue and Options (a message, for you to replace). Continue is there only when the game saves something, and shows only once there's a save; it loads it and goes to the saved level, so tick **The save keeps the level** in Game settings |
| Game over card | Prints GAME OVER, waits two and a half seconds, puts the lives or energy back to full (in a game with [lives](#lives) or [energy](#energy)) and goes to the start |

The cards use the scene's picture, so draw your title on it. A new card's name follows its
kind (Title, Intermission, Menu, Game over) until you type one.

## Kinds of scene

A scene's **Kind**, in its inspector, decides how the player moves there:

| Kind | The player |
|---|---|
| Walk around | moves with the D-pad, seen from above. A talks |
| Platformer | runs, jumps with A and climbs ladders. B talks |
| Point and click | isn't there: taps on the screen and menus drive the scene |
| Shoot-'em-up | flies eight ways and fires with A. B talks |

Platformers and shoot-'em-ups have a page of their own:
[Platformers and shoot-'em-ups](action.md).

## The tools

Above the scene are its tools, as icons. The pointer on one shows its name, its key and what it
does, and while the pointer is over the scene the status bar at the bottom says what the tool
does there:

- **Select** (V): click an actor, trigger or marker to select it, drag to move it. Drag a
  trigger's corner to resize it. **Delete** removes what's selected.
- **Walls** (W): paint walls (red) that the player and other characters can't go through, in
  cells of 8 by 8 pixels, with a brush, lines, rectangles and fills; select them to copy,
  move or flip them; and put down wall stamps (see [Walls](#walls) below).
- **Door / trigger** (D): drag out a rectangle for a new door or trigger.
- **Touch** (T): drag over the cells of the touch grid for a new touch region.
- **Props** (R): pictures on the background, such as trees, rocks and furniture (see
  [Props](#props) below).
- **New actor** (the figure, after the tools): adds a character (see [Characters](actors.md)).
- **New area** (the film strip): plays any sprite's animation in a spot of this scene, over and over (water,
  a flag, a fire): pick the sprite and its animation, and drag it into place. It isn't
  solid, and takes one of the scene's actor slots.
- **Play here** (P): plays the game from this scene, with the player where you click.

In a platformer, **Walls** also shows its three kinds of cell, **Wall**, **One-way** and
**Ladder**, to pick from (see [Action](action.md)).

At the right are the view's buttons: the grid shows or hides the walls, and the magnifiers
zoom out and in, with the zoom between them; the last button fits the scene to the space
again. Ctrl and the mouse wheel zoom too, and holding Space while dragging moves round a
scene bigger than the space.

## Walls

With **Walls** chosen, its row of buttons picks the kind of cell (**Wall**, and in a
platformer **One-way** and **Ladder** too; **Rub out** opens cells) and the shape to paint
with. The keys are the pixel editor's:

| Shape | Key | |
|---|---|---|
| **Brush** | B | Click or drag. Clicking a cell of the kind picked opens it again. Sizes of 1, 2 and 4 cells (`[` and `]`) |
| **Line** | L | Drag from one end to the other |
| **Rectangle** | U | Drag a corner to the other: filled, or (U again, or **Filled** off) its edge only |
| **Fill** | G | Click inside an area: every cell like the one clicked, up to the cells round it |
| **Select walls** | M | Drag a rectangle of cells |
| **Wall stamps** | K | Pick one, then click to put it down, as often as you like |

E switches between the kind picked and **Rub out**. Each stroke, shape or fill is one step
for Undo.

**Selecting.** Cells selected can be copied (Ctrl+C), cut (Ctrl+X) and deleted (Delete),
dragged somewhere else, or flipped across or down with the buttons on the right. Ctrl+V
pastes cells copied in any scene: they follow the pointer until you click to put them down
(Esc drops them). Tick **With what's on them** to copy, cut and move the characters, doors,
triggers, animated areas and collectables standing on the cells too.

**Guess the walls** works them out from the background's picture, to save painting what the
picture already shows. Nothing changes yet: the walls it would paint are shown over the
scene, those that are new outlined.

![The walls guessed for a house, shown over the picture](../images/guess-01-house.png)

- Click a cell, or drag over several, to put the guess right: a wall becomes open, and an
  open cell becomes the kind picked.
- **Eagerness** to the right makes paler and thinner things walls; to the left, only the
  darkest.
- **Outlined shapes are solid**: something small with a black outline is a wall all through,
  and so is a space nothing can get to.
- **Rugs and tops are open**: rugs are walked on, and characters go behind the tops of trees
  and pillars.
- **Use layers and stamps**: a background's layers can say **Walls** or **Not walls** (see
  [Art](art.md)), and stamps on stamp layers bring their own walls.
- If the scene has walls already, **Keep** leaves them and fills in round them; **Replace**
  lets the guess decide every cell.
- **Keep with the picture** saves the walls with the background too: a scene given that
  background later begins with them.

**Apply** (Enter) paints them, as one step for Undo; **Cancel** (Esc) leaves the scene as it
was. With cells selected first (**Select walls**), only those are guessed. In a platformer,
thin platforms become one-way and rungs become ladders. Doors, and where the player starts,
stay open. On the library's pictures about 19 cells in 20 come out right; light walls
without an outline are what it misses most, so look it over.

**Wall stamps** are shapes of walls kept to put down again: a row of platforms, a staircase,
a doorway. With cells selected, **Make a wall stamp** keeps them as one of your game's; the
strip under the buttons then shows them with the ready-made ones (a room's outline, gaps
for doorways, a platform, stairs, and in a platformer a one-way ledge and a ladder), the
walls of your picture stamps that have any, and those in My library. Click one, then click
in the scene: its middle goes where you click, and it stays in hand for the next until you
press Esc. Right-click one of your game's to rename it, save it to My library or delete it.
A stamp's open cells open what's under them, so a doorway gap cuts through a wall.

Wall stamps are only for drawing: the game gets the walls they put down, never the stamps.
They are kept in your game's `walls` folder, and My library's in its own.

## Props

A prop is a picture from your sprites, or the library's, put on a scene's background: a
tree, a rock, a barrel, a table. Choose **Props** (R): beside the scene are the pictures,
the game's first and then the library's. Click one, then click the scene where it goes;
a picture from the library is added to your game as you place it. Dragging a sprite from
the sidebar onto the scene places it too.

Props are placed on the 8-pixel grid (untick **Snap to 8 pixels**, or hold **Alt** while
dragging, to place them anywhere). Click one to select it, drag it to move it; **Delete**
removes it and **Ctrl+D** copies it. Beside, a prop has:

| Setting | What |
|---|---|
| Picture | the sprite it shows, and its animation, facing and frame |
| Still or Animated | still: one frame, drawn into the background, costing nothing while the game runs; animated: its animation plays, as an animated area, taking one of the scene's 16 actor slots |
| Flip | mirrored left to right |
| Adds walls | the cells its hitbox covers become walls, shown crossed: move the prop and they move with it |
| Order | to the back, back one, forward one, to the front: later props are drawn over earlier ones |
| Shades | **Lighter**, **Darker**, or a shade for each of its own, so a picture drawn for a light floor reads on a dark one |

A prop is part of the background, so actors and the player always walk in front of it. The
scene's own settings say what its props cost: nothing more when every scene with that
background has the same props, or an image bank for the picture with them drawn in when
another scene shows the background without them.

**Make it an actor**, beside a prop's Duplicate, puts an actor in its place showing the
same picture, so you can give it a script: a sign that says something, a chest that opens.
It takes one of the scene's 16 actor slots. The other way, an actor with no scripts that
stays put has **Make it a prop**; when it would be still, the actor says so, as a prop it
frees its slot. Both keep the picture where it is: a solid actor's prop adds walls, and the
way it faces and its shades come along.

## Triggers and doors

A **trigger** is an invisible rectangle. Its **On entering** script runs when the player walks
into it, and **On leaving** when they walk out.

The simplest trigger is a door: pick a scene under **Leads to**, and the trigger takes the
player there. It is named after where it leads, such as *Door to Garden*, unless you have
named it yourself. In the scene it leads to, a faint player in a dashed box, labelled *from ...*,
marks where they arrive (hover over it to be reminded). It starts just inside that scene's door back, or else just inside the doorway facing
this one (the left wall's, for a door on the right), so the player never arrives on a door.
Drag it to move it. Click it to see which door it belongs to.

A new scene in a new game has the first room's picture turned round, with its doorway on the
left, ready for a door from the first room's doorway on the right.

A door is just a trigger whose script says **Go to a scene**, so you can add events before it,
as in [A locked door](../tutorials/locked-door.md).

## The start

The game starts in the scene named under **Start in** in [Game settings](editor.md#game-settings),
at the **Start** marker. Drag the marker to move it. The start scene is listed first.

## A pause menu

In a scene with a player, **Pause menu** in **Add to the scene** (at the top of the scene's
inspector, with nothing selected) adds a pause menu to
**On entering the scene**: the Pause button opens a menu over the scene, and everything else
holds still until it closes: the player, the characters, their animations and the other
scripts. Its options are **Resume** (Pause and B pick it too), **Restart level** (in a game
with [levels](#levels)) and **Quit to title**, which goes to the start. Change them as you
like; any menu with **Pauses the game** ticked works the same way. Add one to each level's
scene. The canvas doesn't show it, since it appears only when the game is paused.

## Lives

In a scene with a player, **Lives** in **Add to the scene** gives the player lives:

- The game gets a **lives** variable, 3 at the start, unless it has one.
- The game's **HUD** shows them as hearts, in a band across the top of the screen that the
  game makes if it has none. **HUD** in the sidebar moves and changes it; a title or another
  card shows none.
- **On entering the scene** sets **hurt** to 0, so nothing hurts the player as it arrives.
- **When the player is hit** calls the custom script **Lose a life** (under Scripts at the
  left), which takes a life (the HUD loses a heart by itself) and flashes the player, who
  can't lose another for a second (the game's **hurt** variable is 1 meanwhile). With none
  left, the game goes to a **Game over** card, which it makes if the game has none: it puts
  the lives back to full and goes to the start.
- If the start has no player (a title card or a menu), it puts the lives back too as it
  starts, so a new game always has them all.

What hits the player is set by **The player's "When the player is hit" runs when it is
touched by**, in the same inspector, and each character's **Group**. Add lives to
each level's scene; they all share the one variable and the one script. To take a life
another way, add a **Call a script** event for **Lose a life** to that script. A [pit or a hazard](action.md#pits-hazards-and-checkpoints)
does that itself.

## Energy

**Energy**, in **Add to the scene**, is the other choice to lives, as in an arcade adventure.
A game has one or the other: once it has energy, **Lives** is greyed, and the other way round.

- The game gets an **energy** variable, 100 at the start, unless it has one.
- The game's **HUD** shows it as a bar, full at 100, in the band across the top of the screen.
- **When the player is hit** calls the custom script **Lose energy**, which takes 25 and
  flashes the player, who can't lose more for a second. At none, the
  game goes to the **Game over** card, which puts the energy back to full.

Change how much a hit takes in **Lose energy** itself. A pit or a hazard calls it too.

## Weather

**Weather**, in a scene's settings, is an effect that falls over the whole screen from the
moment the scene starts: **Rain**, **Snow** or **Falling leaves** from the library, or an
effect of your own that starts along the top of the screen. It stays with the view as a large
scene scrolls. In a platformer, **Landing** below it is an effect at the player's feet each
time they land. See [Particles](particles.md).

## A room's name

**Show its name at the bottom**, in the scene's inspector, prints the scene's name centred on
the screen's bottom row as the scene starts, before **On entering the scene** runs: the room's
name in an adventure. It is on a panel with a border, so it reads over any background. It
changes when you rename the scene, and must fit on one line (31 characters, with the panel's
edges).

## Coins

**Coin**, in **Add to the scene**, places a coin, a [collectable](collectables.md), in a free
spot. Add it again for another, and drag each where you want it. The first makes the kind
**Coin**, which comes back each time its scene starts, and the game's **coins** variable.
Touching a coin adds one to **coins**, which a coin and the count show at the right of the
game's **HUD**; in a game with lives, every 100 coins is a life. A start with no player puts
it back to 0. Change what a coin does in Game settings'
**Collectables**.

## Swords, enemies, keys and hearts

Two plain pieces come first in **Add to the scene** in walk-around scenes and platformers:
**Character**, someone who says *Hello!* when the player walks up and presses A (change what
they say and their sprite in the inspector), and **Door**, a way to the first other scene,
arriving by a door there if it has one (pick another scene in the door's inspector).

A walk-around scene has its own pieces, under the same **Add to the scene**:

- **Sword**: B swings a sword. The custom script **Swing the sword** sends a slash (the
  **Slash** sprite) the way the player faces, fast and for a moment, then waits a little, so
  the player can't swing without a pause: change its **Wait** for a quicker or slower sword.
  If the player's sprite has an **attack** animation that plays once when you add the sword,
  as the library's **Hero** does, it plays too. The player is then hurt
  by enemies only (group 2 in "When the player is hit" runs when it is touched by), never by
  its own slash.
- **Enemy**: a **Slime** that wanders, with its own **health** variable (3). Each slash
  takes one, flashes it and knocks it back the way the player faces (as far as a wall), and
  at none it dies. Its touch takes a life: the scene gets
  lives if it has none.
- **Key**: a key to pick up. It adds one to the game's **keys** variable, which a key and the
  count show in the game's **HUD**.
- **Locked door**: a door that blocks the way. Walking into it with a key uses the key and
  opens it; without one, it says it's locked.
- **Heart**: gives back a life, up to as many as the game starts with.

The player and their enemies play **hurt** when they're hit, as they flash, and **die** at the
end, if their sprites have those animations and they play once or hold on their last frame.
The library's heroes, its ship and all its enemies have both. For a sprite of your own, draw them under those
names. While an enemy dies it can't hurt anyone, and the player is held still until the
**Game over** card.

Each is made once (its sprite, its script, its variable) and then reused, so add it again for
another, or **Duplicate** one, and drag each where you want it. Change the sprites, the
numbers and the scripts as you like: they are ordinary actors and events.

## Levels

The **Levels** list in [Game settings](editor.md#levels) gives the game's levels in order.
Each is a scene, and in a scene with a player, where they arrive and which way they face. The
same scene can be more than one level. **Go to the next level** and **Go to a level** (see
[Events](events.md#scene)) go through them, and `engine.level` is the level playing.

In a level's scene, a player marked *level 1* (or its number) shows where the level begins.
Drag it to move it; click it to set where it is exactly and which way the player faces.

## Touch regions

The Game.com's screen is a touch screen. The console reads it as a grid of 13 by 10 cells,
each about 15 by 16 pixels, so a **touch region** is a group of whole cells. Its **When
tapped** script runs when the player taps one of its cells, and its **When the stylus is let
go** script when the stylus is lifted after touching one of them. A tap anywhere else runs the
scene's **When tapped elsewhere** script, and letting go there its **When the stylus is let go
elsewhere** script.

In Play, click the game's screen to tap it.

## The scene's own scripts

Select nothing (click an empty spot with **Select**) to see the scene's inspector. Besides
its name, kind and background, it has scripts:

| Script | Runs |
|---|---|
| On entering the scene | once, when the player arrives |
| Every tick | about 60 times a second, for as long as the player is here |
| When tapped elsewhere | on a tap outside every touch region |
| When the stylus is let go elsewhere | when the stylus is lifted outside every touch region |
| When the player is hit | when something touches the player (see [Characters](actors.md#hitting-things)) |

## Scenes larger than the screen

The screen is 200 by 160 pixels. A scene is the size of its background, so a larger
background makes a scene that scrolls: the view follows the player and stops at the edges.
Backgrounds can be up to 2040 pixels each way, in multiples of 8. See
[Pictures and animation](art.md).
