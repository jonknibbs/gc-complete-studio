# Particles

Sparks when a sword hits, smoke from a campfire, snow over a whole scene: small pictures that
fly, fall and fade by themselves. The console draws them, so they take none of a scene's
actors, and they never touch anything. The tutorial
[Sparks and smoke](../tutorials/sparks-and-smoke.md) puts some in a game step by step.

## Using an effect

| To have | Do this |
|---|---|
| A burst, once: a hit, a splash, a sparkle | In a script, **+ Event**, **Particles**, **Particles burst** |
| Something that keeps going: a fire, a trail behind a rocket | **Start emitter**, on an actor (it follows) or at a place; **Stop emitter** ends it |
| Rain, snow or leaves | A scene's **Weather**, in its settings |
| Dust as the player lands | A platformer scene's **Landing**, in its settings |

Each of these has a list of effects: the ones in your game, then the library's. Picking one of
the library's adds it to your game.

Some arrive by themselves. A **Coin** bursts a Sparkle as it's collected and an **Enemy** a puff
of Dust as it's beaten: both are ordinary events in their scripts, to change or delete.

## The library's effects

- **Bursts**: Spark, Hit, Explosion, Dust, Sparkle, Splash and Confetti.
- **To keep going**: Smoke and Fire.
- **Weather**: Rain, Snow and Falling leaves.

They're copies once they're in your game, so change them as you like.

## The Particles editor

Click an effect under **Particles** in the sidebar, or the **+** there to make one. The screen in
the middle shows it as the console will draw it, over the scene picked in **Behind it**.

![The Smoke effect in the Particles editor](../images/sparks-02-thinner.png)

- **Burst again** makes one now. **Bursts** makes another each time the last has gone;
  **Emitter** keeps it going. **Hold still** stops everything, to look closely.
- Click the screen, or drag, to move where it starts.
- Change any setting on the right while it runs.

| Group | What it sets |
|---|---|
| Shape | The frames each particle shows in turn, the last one until it goes, and how long each lasts |
| How many | Particles in a burst, the time between an emitter's bursts, and whether it stops by itself |
| Where from | A point, anywhere in a box round it, or along the top of the screen (weather) |
| Motion | The direction and how far either side of it they spread, the speed, gravity, how much the air slows them, and what they do at walls |
| Life | How long they last, whether they're above or behind the actors, and whether they go on while the game is paused |

Where a setting has two numbers, each particle picks one between them. A gravity below 0 makes
them rise.

### Drawing a frame

A frame is a square of one shade, or a picture of up to 8 by 8 pixels. **Draw it** turns a
square into a picture and opens the pixel editor under the screen. **Import a sheet...** takes a
picture with the frames side by side, in cells of 8 by 8.

## How much is too much

A game has room for **16 particles** on the screen, and **4 emitters** running, the weather
among them. When there's no room a new particle doesn't appear; the ones showing carry on.

Speed usually runs out first. Each particle is drawn afresh every frame, and costs about as much
as a character standing still. Under the preview, the editor says how much of a frame the
effect takes. The **Particles** meter, at the bottom of the window, is for the scene with the
most. The **CPU** meter counts the time they take with everything else in the scene, and the
build warns about a scene that may [slow down](limits.md#when-a-scene-slows-down). To make room:

- a longer time between an emitter's bursts, or a smaller burst;
- a shorter life;
- snow in a scene with few characters, rather than in the busiest.
