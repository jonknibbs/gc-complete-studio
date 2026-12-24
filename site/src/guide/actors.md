# Characters

Anything in a scene that isn't part of the background is an **actor**: people, monsters,
chests, signs, bullets. The player is an actor too, in every scene.

**New actor** (the figure), in a scene's tools, adds one in a free spot. Select it to see its inspector.

Under **Actors** in the sidebar are the actors of the scene that's open: click one to select
it. The **+** beside **Actors** (**Place an actor**) has more to choose from, put in the
scene open:

- **Ready-made**: a character who says Hello!, an enemy, a key, a locked door or a heart,
  the same pieces as the scene's **Add to the scene**. (Coins are collectables: they're under
  **Collectables** in the sidebar.)
- **From the library**: actors with their scripts written, such as a shopkeeper who sells
  potions. Each says what it does.
- **Characters from the library**: people to talk to, placed saying Hello!.

**Duplicate**, beside **Delete actor**, adds a copy 16 pixels to its right, with its scripts
and its own variables (renamed, `steps_2` for `steps`), and selects it.

## Settings

| Setting | What |
|---|---|
| Name | How scripts refer to it (`old_man.x`) |
| Sprite | Its picture and animations (see [Pictures and animation](art.md)) |
| Position, Facing | Where it stands and which way it looks at the start |
| Solid | Whether the player and other actors bump into it |
| Visible | Whether it's shown at the start. **Show** and **Hide** change it |
| Shades | Drawn as it is, as a silhouette, in other shades, or flashing |

## Talking

**When the player talks to it (A), it says:** is the quickest way to give an actor words. A
blank line starts a new text box. Under it, **On the console** shows each box as the game
will draw it: in capitals, wrapped into lines, in the console's font. A box holds 3 lines of
31 characters; one that doesn't fit says so in place of its picture.

The player talks to an actor by standing next to it, facing it, and pressing A (B in
platformers and shoot-'em-ups). For anything more than words, such as questions, rewards or
moving about, use its **When talked to** script.

## Scripts

| Script | Runs |
|---|---|
| When talked to | when the player talks to it. The player can't move until it ends |
| At the start | once, when the scene starts |
| Every tick | about 60 times a second |
| When hit | when something in its **Hit by** list starts to touch it |
| When an animation ends | when an animation that plays once finishes |
| When stomped on | in a platformer, when the player lands on it, if **Stomped on** is ticked (see [Stomping](action.md#stomping)) |
| When it notices the player | each time it notices the player, if it does (see [Noticing the player](#noticing-the-player)) |

## Moving by itself

Under **Moving and hitting**, **Moves** says how an actor gets about without a script:

| Moves | What it does |
|---|---|
| Stays put (scripts move it) | nothing, unless a script moves it |
| Wanders about | every second or so, stands or walks a random way |
| Follows the player | walks towards the player, and stops when it touches them |
| Runs away from the player | stands until the player is within 48 pixels, then walks away until they aren't, or a wall or the edge stops it. For another distance, see [Noticing the player](#noticing-the-player) |
| Patrols: walks, turns back at walls | walks the way it faces, and turns round when stopped. With **Between two points**, walks to a point and back (below) |
| Walks a path: from point to point | walks to each of its points in turn, then back (see [Walking a path](#walking-a-path)) |
| Flies straight on, round the screen | flies the way it faces, through walls, and comes back in at the other side |
| Zigzags on, round the screen | flies like that, swaying from side to side by **Sway** pixels |
| Moving platform | in a platformer: goes back and forth the way it faces for **Range** pixels, carrying the player (see [Moving platforms](action.md#moving-platforms)) |

**Speed** is in pixels a tick: 1 is about 60 pixels a second, and 0.5 is half that. Walls,
solid actors and the edges of the scene stop actors that walk. Nothing moves while a text
box is open.

In a platformer, actors that wander, follow, run away, patrol or walk a path fall, and walk
only left and right. A patrolling actor turns back at the edge of a ledge.

### Patrolling between two points

Tick **Between two points** under a patrol. A gold handle appears on the scene where it
turns back, with the actor drawn faintly there: drag it to where it should go. It walks from
where it stands to that point and back, across or up and down (in a platformer, across).
**Distance** sets the same thing in pixels. A wall on the way still turns it back early.

### Walking a path

Pick **Walks a path: from point to point** for a route with corners: a guard doing the
rounds of a room. Its first point appears 32 pixels the way it faces, numbered, with the actor
drawn faintly there; drag the gold handles to place the points. **Add a point** adds the
next one round the corner from the last, up to 16, and **Remove the last** takes one off.

It walks from where it stands to point 1, point 2 and so on, then back the way it came to
where it started, over and over. Tick **Round** and from the last point it walks straight back
to its start instead, going round and round. A point it can't reach, because a wall is in the
way, it gives up on and walks on to the next.

Changing the actor to move another way takes the points off the scene. They aren't lost:
choose the path again and they are back. While a **Set movement** event in the scene sends the
actor along its path, they stay in sight, drawn fainter.

## Noticing the player

Click an actor on the scene. In the inspector on the right, **Noticing the player** is the
section under **Moving and hitting**. Tick **It notices the player when they come close** to give
an actor a mind of its own: a guard who chases you once you're close, a chicken that runs
off. While it's selected, a gold box on the scene shows where it looks.

| Setting | What |
|---|---|
| Within | how close the player has to come, in pixels between the two |
| Then it | what it does then: chases the player, runs away, stops where it is, wanders, patrols or flies off |
| Only sees what's in front of it | it notices the player only the way it faces, so you can creep up behind it |
| Twice as fast once it has seen them | it speeds up while it's after you (or running from you) |
| Gives up when they get away, and goes back | once you're 16 pixels further away than **Within**, it walks back to where it saw you and carries on as before. Untick it and once it has seen you, it keeps at it until the scene starts again |
| Gives up after a while | after **After** seconds (1 to 60) it gives up however close you are, and goes back. It won't notice you again until you've gone further than **Within** and come back |

Its **When it notices the player** script runs each time it notices you: play a sound,
flash it, say something, or add 1 to a variable that counts how often you were spotted.

An actor walking a path can't wander or patrol once it notices you: it would lose its place.
When it gives up it walks back to where it saw you and on along its path.

Any script can ask too: `guard.near` is 1 while you're within 16 pixels of the actor called
Guard (`guard.near(40)`: 40), and `guard.sees` only while you're in front of it as well. Use
them in an **If**, or in an actor's **Every tick** script (see
[Variables and expressions](variables.md)).

### Changing how an actor moves

The **Set movement** event (Actors) changes how an actor moves from then on: a shopkeeper who
follows you once you've paid, or a guard who stops walking his rounds. Pick the actor, how it
moves, and if you like a new speed (otherwise it keeps its own). **Walks a path** sends it
along the points it was given in the scene. One that notices the player still does, and if
it has already seen you it moves the new way now and goes back to it when it gives up.

## Hitting things

Every actor can belong to a **group**: the player is in the player's group, and others can
be in group 1, 2 or 3. **Hit by** lists the groups whose touch runs the actor's **When hit**
script. For example, give enemies group 1, have the player's shots fly in group 2, and tick
group 2 in each enemy's **Hit by**: a shot that reaches an enemy runs its **When hit**.

A touch counts once, when it starts. Standing against an actor doesn't keep hitting it.

The scene's **When the player is hit** script works the same way for the player, with its own
**Hit by** list above it.

## Projectiles

**Launch a projectile**, an event in the **Actors** group, sends a sprite flying from an
actor's middle: in a direction, or the way the actor faces, at a speed, in a group. It flies
through other actors, and disappears when it hits something in a group it hits, a wall or
the edge of the scene, or, if you tick **Disappears after a while**, after some ticks. Each
projectile takes one of the scene's 16 actor places while it flies.

**Remove** takes an actor out of the scene for good (until the scene starts again), and stops
its scripts. The player can't be removed: hide it instead.
