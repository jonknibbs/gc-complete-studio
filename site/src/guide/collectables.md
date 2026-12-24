# Collectables

Coins to grab, gems hidden around the world, hearts in hard-to-reach places: things the
player collects by touching them, and that the game counts. They work in every kind of scene:
walk-around, platformer and shoot-'em-up.

## Kinds and the ones placed

A game has **kinds** of collectable, such as Coin and Gem, and places as many of each as it
likes in its scenes. Each kind has:

| Setting | What it does |
|---|---|
| **Name** | What it's called in the editor, in expressions (`gem.taken`) and in text (`{$Gem}`) |
| **Sprite** | Its picture. The library's **Collectables** have coins, gems, stars, hearts and more |
| **Comes back each time its scene starts** | Ticked, it's like a coin: collected again on every visit, and not kept in the save. Unticked, each one stays collected for good: across scenes, after a Game over, and in the save |
| **On collect** | A script that runs each time one is collected, after it's counted: play a sound, add to a score, give a life |

**New collectable**, among the tools above a scene's canvas, or the **+** beside
**Collectables** in the sidebar, places one in a free spot in the scene open: of the kind last
placed in that scene, or a new Coin in a game that has none yet. Drag it where you want it.

A collectable's inspector has two parts:

- **This coin only**: its **Kind** (or a new kind from the library's) and where it is.
- **Every Coin**: its kind's settings. A change here changes every coin in the game, and any
  placed later; the inspector says how many that is, and in which scenes. So to give ten coins
  a new sprite or a sound when collected, change one of them.

The sidebar's **Collectables** lists each kind as **Every Coin**, with how many are placed.
Click it to change what they all look like and do. Under it are the ones in the scene open:
click one to select it on the canvas.

Game settings lists the kinds under **Collectables** too, each with how many are placed.
Deleting a kind deletes every one placed.

## A kind of your own

A kind is just a name and a picture, so anything can be one: a feather, a key fragment, a
letter of a word. **+ New kind**, at the end of the sidebar's **Collectables**, and **+ Kind**
in Game settings both offer:

- **From the library**: Coin, Gem, Star, Heart, Potion, Power-up and Extra life, each with
  its picture (added to the game's sprites).
- **From your sprites**: any sprite of the game. The kind is named after the sprite.

The new kind opens in Game settings: rename it there, and set whether it comes back and what
**On collect** does. A collectable's **Kind** list offers the same, to make a new kind and
switch that one to it.

A coin is a collectable, not an actor, so it isn't under **Actors**. The scene's **Add to the
scene**, **Coin**, places one and also counts coins in the game's HUD.

The scene list shows a coin and a number beside each scene that has collectables. Hover over it
to see what they are. The world view writes the same under each scene: *3 Gems, 1 Coin*.

![A gem's inspector: its kind and place, then every gem's settings](../images/collectables-01-inspector.png)

## Counting them

Expressions ask each kind how many:

| Write | Means |
|---|---|
| `gem.taken` | how many have been collected, in the whole game |
| `gem.total` | how many are placed in the whole game |
| `gem.left` | how many are still to collect, in the whole game |
| `gem.here` | how many are still to collect in the scene playing |

Text shows the same counts: **Print text** with `Gems {$Gem}/{$Gem.total}` prints *Gems 3/20*.
Put it in a scene's **On entering the scene**, and again in the kind's **On collect**, to keep
it up to date. `{$Gem.left}` and `{$Gem.here}` work too.

For a kind that comes back, `taken` counts every one collected since the game was switched on.

## Events

Two events, in the **Objects** group of **+ Event**:

| Event | What it does |
|---|---|
| If all are collected | Runs **Then** if every one of a kind has been collected, in **this scene** or **the whole game**; else **Else**. Open a door once the room's gems are all gone |
| Put collectables back | Every one of a kind (or of every kind) is back where it was placed, and none are counted collected: for a new game. In the scene playing they come back when it next starts |

A Game over doesn't put them back by itself. A title card that starts a new game can, with
**Put collectables back**.

## Coins

**Coin**, in **Add to the scene**, places a coin. The first one makes the kind **Coin**, which
comes back each time its scene starts, and the variable **coins**: what the player has to
spend, so a shopkeeper can take some, shown by a coin and the count at the right of the game's
HUD. Coin's **On collect** adds one to **coins**, and in a game with lives every 100 coins is
a life.
Untick **Comes back** to make each coin a one-off.

## What it costs

Each collectable that stays collected is one bit of the save, and its kind's count a few
more. **Save data**, at the bottom of the window, shows how much of the save is used. Past its
472 bits the build says how many of them are collectables. A kind that comes back costs
nothing there.

While its scene plays, a collectable takes one of the scene's 16 actor slots, as actors do.
Once it's collected, the slot is free again.
