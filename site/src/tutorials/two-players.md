# A game for two players

This tutorial carries on from [Your first game](first-game.md). Two people, each with a
console and joined by a **link cable**, will race to the old man in the garden: whoever talks
to him first wins. You need only the editor to make it and try it, because **Play two** runs
two consoles side by side with a cable between them.

You'll make three screens around the two rooms you have:

- **Title**, with a menu: 1 PLAYER or 2 PLAYERS.
- **Two players**, which waits for the other console.
- **Winner**, which says who won, and lets the winner choose whether to play again.

## How two players works

Both consoles have the same game on their cartridges. Once they're linked, they play it **in
step**: each sends its buttons to the other, and both run the same scripts at the same
moment. So both always show the same screen, and their variables always agree. You never send
anything across the cable yourself. You make one game, and say which player does what.

## 1. Three screens

Click **World**, then **+ Scene**. Pick **Title card**, leave **The game starts here** ticked,
and click **Create**.

The title card's script goes to a level when A is pressed. This game has a menu instead, so
keep only the first event, **Print "KEY QUEST"**. Click the three dots at the right end of
**Repeat forever** and choose **Delete**, then do the same with **When a is pressed**.

The other two screens start the same way, so copy this one:

1. Right-click **Title** in the list on the left and choose **Duplicate**. The copy opens.
   Change its **Name**, on the right, to *Two players*.
2. Right-click **Title** again, choose **Duplicate**, and name this copy *Winner*.

## 2. The menu

Open **Title**. Below **Print "KEY QUEST"**:

1. **+ Event**, **Text**, **Menu**. Make **Option 1** *1 player* and **Option 2** *2 players*.
   Click the box under **The option picked goes in**, pick **+ New variable**, type *choice*
   and press **Enter**. It will be 0 for the first option and 1 for the second.
2. **+ Event**, **Control**, **If**, with the condition *choice == 1*.
3. Under its **Then**: **+ Event**, **Scene**, **Go to a scene**, and pick **Two players** under
   **Scene**.
4. At the bottom of the script, after the If: **+ Event**, **Scene**, **Go to a scene**, and
   pick **Start**. That's where one player goes.

![The title's script, with its menu](../images/two-01-title.png)

## 3. Waiting for player 2

Open **Two players**.

1. Click **Print "KEY QUEST"** to open it, and change its text to *LINK THE CONSOLES*.
2. **+ Event**, **Text**, **Print text**, with the text *B: BACK*.
3. **+ Event**, **Link**, **Wait for player 2**. Under **Given up or lost, go to**, pick
   **Title**.

![The waiting screen](../images/two-02-wait.png)

4. **+ Event**, **Scene**, **Go to a scene**, and pick **Start**.

**Wait for player 2** opens the link port, and the script stops there until the other console
answers. Then this scene starts again on both consoles. This time they're already linked, so
the wait is over at once and both go on to **Start** together.

**Given up or lost** covers everything that can go wrong: the player pressing B to stop
waiting, and the cable coming out later, in any scene. Without it, the game would stay where
it was.

## 4. Play two

Choose **Game › Play two**, or press **Ctrl+F5**. Two consoles start, side by side.

Click **2 PLAYERS** on the left console's screen. It waits. Now click **2 PLAYERS** on the
right one. A moment later both are in the first room, with two players in it.

![Two consoles, with both players in the first room](../images/two-03-playing.png)

You didn't add the second player: in a scene where the player walks around, player 2 comes in
beside player 1, a shade darker.

The keyboard plays one console at a time: the one with the border, which is the one you
clicked last. The arrow keys and **Z** work as they do in **Play**. A click is also a tap of
the stylus, so while a menu is open, click away from its options unless you want to pick one.
With two game controllers, each plays a console, so two people can try the game.

> **Which console is player 1?** The consoles settle it as they link. In Play two, it's the
> one that starts waiting first. Choose 2 PLAYERS on the left first, and the left is player 1.

Press **Stop** when you've had a look.

## 5. The race

Open **Garden**. The players will arrive side by side at the marker, player 2 on the right.
To be fair to both, drag the old man below the marker and a little to its right, so that he's
between them.

Click him. His **When talked to** script has the words he says. Add to it:

1. **+ Event**, **Control**, **If**, with the condition *engine.linked*. That's true only while
   two consoles are linked, so with one player he just says his words.
2. Under **Then**: **+ Event**, **Variables**, **Set a variable**. Under **Variable**, pick
   **+ New variable**, type *winner* and press **Enter**. Under **Becomes**, type *engine.who*.
3. Under **Then** again: **+ Event**, **Scene**, **Go to a scene**, and pick **Winner**.

![The old man's script](../images/two-04-race.png)

`engine.who` is the player whose script this is, 1 or 2. Player 2 started this one if player 2
was the one who talked to him. The same goes for a door, a tap or a button.

## 6. The winner's screen

Open **Winner**.

1. Change the printed text to *PLAYER {$winner} WINS!* The game puts the variable's value
   where *{$winner}* is.
2. **+ Event**, **Control**, **If**, with the condition *winner == 2*. Under **Then**:
   **+ Event**, **Link**, **Whose turn**, and leave it on **Player 2**.
3. At the bottom: **+ Event**, **Text**, **Menu**, with the options *Play again* and *Stop*.
   Check that **The option picked goes in** says **choice**.
4. **+ Event**, **Control**, **If**, with the condition *choice == 0*. Under **Then**:
   **+ Event**, **Scene**, **Go to a scene**, and pick **Start**.
5. At the bottom: **+ Event**, **Link**, **Back to one player**.
6. **+ Event**, **Scene**, **Go to a scene**, and pick **Title**.

![The winner's script](../images/two-05-winner.png)

Nobody started this script: the scene did. A scene's own script belongs to player 1, so
without **Whose turn** only player 1 could use the menu. **Whose turn** hands the rest of the
script to player 2, when player 2 is the winner.

**Back to one player** closes the link. Both consoles go back to the title, each on its own
again.

## 7. Race!

Press **Ctrl+F5**, and choose 2 PLAYERS on each console. Walk either player through the door.
The other comes too: a door takes both players, whoever opens it.

![Both players in the garden](../images/two-06-garden.png)

Walk a player to the old man, face him and press **Z**. The other player can't close his
words, because this script isn't theirs. Close them, and both consoles say who won.

![Player 2 has won](../images/two-07-won.png)

Things worth trying:

- Click the other console and press **Z**. The winner's menu doesn't answer it.
- Play again, and win with the other player.
- Choose 2 PLAYERS on one console only, then press **X** (the B button): it goes back to the
  title.
- Press **Play** instead, and choose 1 PLAYER, to check that the game still works for one.

## Taking turns

In a board or card game, the players take turns instead of both moving. Make it in a **Point
and click** scene, such as one started from a **Title card**, which has no players walking in
it. Keep whose turn it is in a variable, *turn*, that starts at 1. Then **Repeat forever**:

1. **If** *turn == 1*: **Whose turn**, Player 1. **+ Else**: **Whose turn**, Player 2.
2. A **Menu** or **Ask a question**. Only that player can answer it, and both see it.
3. Do what they picked, and go to another scene if the game is over.
4. **Set a variable**: *turn* becomes *3 - turn*, which turns 1 into 2 and 2 into 1.

The `examples/sticks` project is a whole game made this way. `examples/quest` has a mode for
two players walking around.

## Good to know

- **Variables come from player 1.** As the consoles link, player 1's variables and flags are
  copied to player 2's console, so both start the same.
- **The camera follows player 1.** In a scene bigger than the screen, player 2 can walk out of
  sight. Scenes of one screen suit two players best.
- **Player 2 takes an actor's place.** In a game with link play, a scene's player, actors,
  animated areas and starting objects can be 15 at most.
- **Characters notice only player 1.** One that chases or runs away doesn't see player 2.
- **`player2`** is player 2 in expressions: *player2.x < 40*, for example.
- **Sample effects are silent** while the consoles are linked. Music and other sound effects
  play.
- **Don't load a save while linked.** Each console would load its own, and they'd no longer
  agree.
- **Shoot-'em-ups** have one player, even when linked.

## If it doesn't work

| What you see | What to check |
|---|---|
| Play two says the game has no link play | No script has **Wait for player 2** in it |
| One console waits for ever | Choose 2 PLAYERS on the other one too: both have to be waiting |
| On two consoles, neither finds the other | Both need the same build of the game. After any change, export it and put that same file on both cartridges |
| Both go back to the title during a game | The link was lost: the cable came out, or one console was switched off |
| Player 2 can't answer a menu or a question | It's in a scene's own script, which is player 1's. Put **Whose turn** before it |

`engine.link` says how the link is doing, as a number:
[Variables and expressions](../guide/variables.md) lists what each one means.

## On real consoles

Two players need two Game.coms, a Compete.com cable, and the game on a cartridge in each. Link
play has only been tried in the editor's emulator so far, not on real consoles. See
[Exporting and real hardware](../guide/hardware.md).

## What you learned

- Linked consoles play one game in step, so a script runs on both and their variables agree.
- **Wait for player 2** links them, and says where to go if that fails or the cable comes out.
- Player 2 walks beside player 1 by itself, and starts scripts of its own. `engine.who` says
  whose a script is.
- **Whose turn** hands a scene's script to one player. **Back to one player** ends it.
- `engine.linked` is true while two are playing, so one game can suit one player or two.

The [Link](../guide/events.md#link) events are described in full in the guide.
