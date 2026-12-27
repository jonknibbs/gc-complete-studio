# Events

A **script** is a list of events, run one after another. Every actor, trigger, touch region
and scene has places for scripts in its inspector, and the plus beside **Scripts** in the list at the left makes ones
that any other script can call.

## Working with events

- **+ Event** opens a menu of events, in groups. Type in its search box to find an event by
  name; Enter adds the first one found. The new event goes at the end of the list.
- Each event shows as a card with one line that sums it up. Click the line to open or close
  its form; Escape closes it. Drag the handle at the card's left to move it in the list.
- **...** beside an event (or a right-click on it) moves it up or down, duplicates, copies, pastes after, disables or
  deletes it. A disabled event stays in the script but doesn't run. **Paste**, at the end
  of a list, pastes the copied event there.
- **If**, **Repeat** and similar events have lists of their own, indented under them, each
  with its own **+ Event**.

Fields that take a number accept an expression, such as `coins + 1` or `player.x - 8`: see
[Variables and expressions](variables.md).

## Text

| Event | What it does |
|---|---|
| Show text | Opens the text box, at the bottom of the screen or, with **Where**, the top. A blank line starts a new box; A goes on to the next, and closes the last. The editor checks each box fits: 3 lines of 31 characters |
| Ask for a number | A question on one or two lines and a number under it, between **From** and **To**, starting at the variable's value. Up and Down change it by 1, Left and Right by 10 (hold to go faster); A picks it, and it goes in the variable |
| Ask a question | A question on one line, and 2 to 4 answers to pick with the D-pad and A, or by tapping one. **+ Answer** adds one: three or four show two to a line, up to 13 characters each. The answer goes in a variable: 0 for the first, 1 for the second, and so on. **B button** can pick an answer too, or do nothing |
| Print text | Writes one line of text straight onto the screen, over the background and the actors, without a box: a score, a title, a label. **Row** 0 is the top and 12 the bottom; the line is **Centred**, or starts at a **Column** from 0 (left) to 32. **Ink** is dark, or light for a dark background. **In a box** puts it on a panel with a border, so it reads over any scene: the panel takes a column each side, so it fits from column 1 to 31. It stays until Clear text or the next scene; printing over it replaces only the letters it covers. The scene shows it where it will be. Up to 33 characters; a value counts as 6 |
| Clear text | Removes the printed text on rows **From** to **to** (0 to 12: all of it) |
| Menu | 2 to 8 options printed on the screen, with a cursor: Up and Down move it, A picks, and so does a tap on an option. Placed at a **Row** and **Centred** or from a **Column**; **Two columns** puts two options a row, with Left and Right moving across; **Two rows apart** leaves a blank row between them, so a tap can reach every one. **only if** hides an option unless its condition holds as the menu opens (`engine.saved` for a Continue); the others close up, and each keeps its number. **The cursor starts on** an option, **Wraps round** from the last to the first, and **B button** can pick an option, like Back. The **Cursor** is a `>`, or an actor of the scene, moved beside the option. **In a box** draws the menu on a panel with a border (the cursor is then the `>`). The pick goes in a variable and in `engine.choice`, and the menu's text goes once one is picked. **Pauses the game** holds everything else still while the menu is open, and Pause picks the **B button** option too: see [A pause menu](scenes.md#a-pause-menu) |
| Show the HUD | Shows the HUD (the score, lives and health the game keeps on the screen) again after Hide the HUD, or, with **What**, one of its elements. An element with a condition shows only while its condition holds |
| Hide the HUD | Hides the whole HUD, for a cutscene say, or with **What** one of its elements: its place is the band's colour, or the scene. Show the HUD brings it back |

Text is shown in capitals. To show a variable's value in text, write its name after `{$`,
in braces: `You have {$coins} coins`.

To make printed text blink, like a title's PRESS START, put it in a Repeat with no count:
Print text, Wait 30 ticks, Clear text, Wait 30 ticks. The Repeat never ends, so put a
**When a button is pressed** before it to move the game on. While the text box is open, the
printed text under it is hidden; it comes back when the box closes.

## Control

| Event | What it does |
|---|---|
| If | Runs the events under **Then** when its **Condition** is true. **+ Else** adds events for when it's false |
| Repeat | Runs its events a number of **Times**, or forever if that's empty |
| Repeat while | Runs its events again and again while its condition is true |
| Wait | Waits a number of ticks (60 is about a second) |
| Wait until | Waits until its condition is true |
| Call a script | Runs a script from the **Scripts** list, passing it up to 4 numbers, then carries on |
| Stop this script | Ends the script there |

## Variables

| Event | What it does |
|---|---|
| Set a variable | A number variable **Becomes** a value |
| Add to a variable | Adds to a number variable (a negative number takes away) |
| Random number | A number variable gets a random number **From** one value **To** another, both included |
| Set a flag | Turns a flag on or off |
| Toggle a flag | Turns a flag on if it was off, and off if it was on |

The variable boxes end with **+ New variable** (or **+ New flag**), which makes one there and
then. See [Variables and expressions](variables.md).

## Actors

| Event | What it does |
|---|---|
| Move to | Walks an actor to a place, x and y. **Wait until it arrives** holds the script until it gets there. **Stop at walls** stops it where a wall, a solid actor or the player is in the way |
| Move by | Walks an actor right and down by some pixels (negative for left and up). **Stop at walls** too |
| Put at | Puts an actor somewhere at once |
| Face | Turns an actor to a direction, or towards another actor |
| Show | Shows a hidden actor |
| Hide | Hides an actor: it isn't drawn and doesn't bump into anything |
| Play an animation | Plays one of the actor's animations from the start, optionally waiting until it ends. **Skip if the sprite doesn't have it** goes on without it when the sprite has no such animation, or one that goes round for ever |
| Back to idle and walk | Ends an animation a script played: the actor stands and walks as usual again |
| Wait for an animation's signal | Waits until the actor's animation shows a frame that sends a signal (see [Pictures and animation](art.md#frame-events)) |
| Change shades | Draws the actor as it is, as a silhouette, in other shades, or flashing for some ticks |
| Set speed | How fast an actor moves, in pixels a tick. For the player, how fast it walks. **Back to its own speed** undoes an earlier one |
| Set movement | How an actor moves by itself from now on: stays put, wanders, follows, runs away, patrols, walks its path, flies or zigzags, at a new speed or its own. Not the player (see [Characters](actors.md#changing-how-an-actor-moves)) |
| Launch a projectile | Sends a sprite flying from an actor (see [Characters](actors.md#projectiles)) |
| Remove | Takes an actor out of the scene and stops its scripts. Not the player |
| Stop hits | Nothing hits the actor and touching it hurts no one, for the rest of the scene: for an enemy that is dying |
| Hold the player still | The buttons don't move the player or start scripts, until **Let the player move** or the end of the script |
| Let the player move | The buttons move the player again |

A move walks across first, then up or down. Without **Stop at walls** it goes through
anything in its way; with it, a move blocked on its way across stops there, without going
on up or down.

## Objects

Objects are things the player picks up, carries and uses, that stay where they're left in
every scene and in the save. **New object**, in a scene's tools, makes one; its inspector
says what using it does ([Objects and puzzles](objects.md)).

| Event | What it does |
|---|---|
| Give an object | The player carries it from now on, wherever it was |
| Put an object down | Puts it (or the one picked in the inventory) where the player stands. With no room for it there, the inventory's "no room" line shows |
| Use an object | Runs the first entry of its **Using it** table that fits: the player facing the actor within reach, standing in the trigger, or anywhere. When none fits, the inventory's "nothing happens" line shows |
| Move an object | Puts it in a scene at an x and y. In the scene playing it appears, or goes, at once |
| Take an object away | Takes it out of the world: no scene has it and the player doesn't carry it |
| Put every object back | Every object goes back where it started, and the player carries none: for a new game |
| Open the inventory | A menu of what the player carries. The one picked is "the one picked in the inventory" for Use and Put down, and `key.used` in expressions. **B closes it** can be turned off |
| The adventure's tap | For a scene's **When tapped elsewhere** script: a tap on the player opens the inventory, or puts down the object in hand; a tap on a character within reach talks to it (an object: picks it up), or uses the object in hand on it; a tap anywhere else uses the object in hand there |
| If all are collected | Runs **Then** if every one of a kind of collectable has been collected, in this scene or the whole game; else **Else** ([Collectables](collectables.md)) |
| Put collectables back | Every collectable of a kind, or of every kind, is back where it was placed, and none are counted collected: for a new game |

## Scene

| Event | What it does |
|---|---|
| Go to a scene | Goes to a scene, with the player arriving at an x and y, facing a direction. **Transition**: a cut, a fade through black, or a white flash |
| Go to the next level | Goes to the level after the one playing (the first, if none is), with a **Transition**. After the last level it goes to the scene after the levels, the start unless the project says another, and the level is 0 again |
| Go to a level | Goes to level number **Level** (1 is the first), which can be a sum or a variable. 0, or a number past the last level, goes to the scene after the levels |
| Shake the screen | Shakes everything on the screen for a number of ticks (60 is about a second), by 1 to 4 pixels. The script waits until it's over |

## Input

| Event | What it does |
|---|---|
| Wait for a button | Waits until one of the ticked buttons is pressed. **A tap on the screen counts too** makes a tap count as well, and **letting go of the stylus counts too** the stylus lifted |
| When a button is pressed | From now on, until the scene ends, each press of the button runs the events under **Do**. Not while the text box is open, and not again while they still run. Handy for a menu on Pause, or a jump or an attack of your own |
| Forget a button | The button no longer runs the events **When a button is pressed** gave it |

## Link

Two consoles on a Compete.com cable, each playing the same game, as player 1 and player 2.
Once they are linked, both consoles play the same game in step: each sees the same screen,
the camera following player 1. In a scene with a player, player 2 walks beside player 1 (a
shade darker), with the other console's buttons, and talks, uses triggers and taps for
themselves. **Play two** in the Game menu plays the game on two consoles in the editor: the
keyboard plays the one you clicked last, which has a border. With game controllers, the first
plays player 1's console and the second player 2's. Which console is player 1 is settled as
they link: in Play two, it's the one that starts waiting first. The tutorial
[A game for two players](../tutorials/two-players.md) makes a game with these events.

| Event | What it does |
|---|---|
| Wait for player 2 | Opens the link port and waits until the other console, playing the same build of this game, answers. B gives up. Once they answer, player 1's console sends its variables and flags to player 2's, and the scene playing on player 1's console starts again on both: this event is over at once then, and the script goes on with both consoles in step. While it waits the scene goes on, so it can show `engine.link`. With **Given up or lost, go to**, that scene is next if B gives up, or if the link is lost later: the cable pulled, the other console quiet for two seconds, or the consoles' games falling out of step |
| Back to one player | Closes the link port. Sample effects play again. Run it on both consoles at the same point (as both play the same scripts, they do) |
| Whose turn | From here, this script's text boxes, choices, menus and button waits take player 1's or player 2's buttons. A script player 2 starts (talking, a trigger, a tap or a button of theirs) is theirs already; this hands a scene's own script from one player to the other, as a turn-based game does. `engine.who` says whose a script is |

Sample effects are silent while the link is open: the link port's clock is the one samples
use. Music plays.

## Particles

Sparks, smoke, dust and weather: see [Particles](particles.md).

| Event | What it does |
|---|---|
| Particles burst | One burst of an effect: **on an actor** (at its middle), **at a place** (an x and y), or **where the stylus touches**. The script goes on at once |
| Start emitter | Keeps bursting an effect at a place, or on an actor, following it, until Stop emitter, until the actor is removed, or until its bursts are done. 4 can run at once, the scene's weather among them |
| Stop emitter | Stops the emitters of one effect, or of every effect; with **Only those on an actor**, just that actor's. Particles already out finish |

## Sound

| Event | What it does |
|---|---|
| Play music | Plays a tune from the start, round and round, until other music or **Stop the music** |
| Stop the music | Silence. Sound effects still play |
| Play a sound effect | Plays a sound effect once, over the music |

See [Music and sound](sound.md).

## Save

| Event | What it does |
|---|---|
| Save the game | Keeps the saved variables in the console's memory, in place of the last save |
| Load the save | Puts the saved variables back as they were saved. Nothing changes if there is no save |
| If there's a save | Runs **Then** if the game has a save, else **Else** |
| Erase the save | Removes the save |
| Show the password | Shows a password for the player to write down. A closes it |
| Enter a password | A screen for typing a password. **Then** runs if it's right (its variables are loaded), **Else** if it's wrong or the player gives up |

See [Saving and passwords](saving.md).

## Other

| Event | What it does |
|---|---|
| Comment | A note to yourself. It does nothing in the game |
| Call routine | Calls a routine of the game's own assembly, passes it up to eight numbers, and can keep the one it gives back. See [Your own assembly](../programmers/your-own-assembly.md) |
| VM bytecode | Bytes put into the script as they are, for engine work. See [Under the hood](../programmers/under-the-hood.md) |
