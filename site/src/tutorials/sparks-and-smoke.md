# Sparks and smoke

This tutorial brings a winter camp to life with [particles](../guide/particles.md): smoke from a
campfire, a sparkle from a coin and snow in the wood next door. Everything comes from the
library. It takes about ten minutes.

## 1. Start from the library

Click **New game...**, call it *Winter Camp*, pick **Top-down** under **Start from** and click
**Create**. The game opens in the **Grass field**.

## 2. Smoke from a campfire

1. Click **Props** in the tools above the scene. Under **From the library**, click the
   **Campfire**, then click the grass to the left of the hero.
2. Click **Select** in the tools, then an empty part of the scene, to see the scene's own
   settings.
3. Under **Scripts**, **On entering the scene** is open. Click the last **+ Event**, then
   **Particles**, then **Start emitter**.
4. For **Effect**, choose **Smoke**, from the library's part of the list.
5. For **Where**, choose **at a place**, and type *60* for **x** and *116* for **y**: just above
   the fire. If you put your campfire somewhere else, use its place.

![The smoke started as the scene starts](../images/sparks-01-smoke.png)

An **emitter** keeps going: this one puffs smoke for as long as the scene lasts.

## 3. A little less smoke

The bottom left of the window now says there's a warning. Click it: this scene has more going
on than the console can draw in time, once the coin sparkles too. Less smoke is enough to fix it.

1. Under **Particles** in the sidebar, click **Smoke**. The smoke rises on the screen in the
   middle, just as the console will draw it.
2. Under **How many**, change **A burst every** from 9 ticks to *24*. There are fewer puffs at
   once, and the line under the screen says how much of a frame they take.

![Fewer puffs, and the warning gone](../images/sparks-02-thinner.png)

The warning goes. Try the other settings while it runs: **Gravity**, **Speed** and **Direction**
change it at once, and **Undo** takes back what you don't like.

## 4. The coin's sparkle

Click **Grass field** in the scenes list, then the coin on the right. Its **On collect** script
has a **Burst of Sparkle** in it: the library's coins come with one.

![The coin's script, with its burst](../images/sparks-03-coin.png)

A **burst** happens once. To give anything else one, such as a chest or a door, add **Particles
burst** to its script in the same way.

## 5. Snow in the wood

1. Click **Door / trigger** in the tools and drag a rectangle over the right-hand end of the
   road. Under **Leads to**, choose **Snowy wood**.
2. Click **Snowy wood** in the scenes list.
3. In its settings, click the list beside **Weather** and choose **Snow**.

![Choosing the wood's weather](../images/sparks-04-weather.png)

## 6. Play it

Press **Play**. The fire smokes by itself. Walk up and to the right to collect the coin.

![Smoke from the fire, and the coin's sparkle](../images/sparks-05-playing.png)

Then take the road off the right-hand edge, into the snow.

![Snow falling in the wood](../images/sparks-06-snow.png)

## What you learned

- **Start emitter** keeps an effect going; **Particles burst** makes it once; a scene's
  **Weather** falls over the whole screen.
- The library's effects are in every list that asks for one.
- The Particles editor shows an effect as it will look while you change it.
- When the build warns that a scene has too much going on, fewer particles is a quick fix.
