# Score, lives and health

This tutorial carries on from [Your first game](first-game.md). The game gets a **HUD**: the
score, lives as hearts and a health bar, along the top of the screen. The garden gets a thorn
bush that hurts, and talking to the old man scores 10 points. You won't write any script to
draw them. The console redraws each one by itself whenever its value changes.

## 1. The HUD

Click **HUD** in the sidebar. The game has no HUD yet. Under **Elements**, click the three
starting points in turn:

- **+ Score** adds SCORE and the `score` variable in 5 digits.
- **+ Lives as hearts** adds the `lives` variable as hearts, from the library's heart.
- **+ Health bar** adds a `health` variable as a bar out of 100.

Each one makes its variable if the game hasn't got it, and the first one makes a **band at
the top**: a strip of the screen the scene isn't drawn in. **Behind it** shows a scene under
the HUD, as the player will see it.

![The HUD view with the score, the hearts and the health bar](../images/hud-01-view.png)

Click an element to see its settings on the right, or drag it on the screen to move it.
**Where** changes the band: at the bottom, taller, black, or over the scene instead.

## 2. Values to try

Under the screen, **Values to try** has a slider for each variable the HUD shows. Drag
**lives** down to 1: two of the hearts go empty. Drag **health** to see the bar empty out.

![Lives tried at 1: one heart full, two empty](../images/hud-02-values.png)

The sliders only change what the HUD view shows. The game still starts with 3 lives and full
health. **Back to their starting values** puts the sliders back.

## 3. A thorn bush

Open **Garden**. The HUD's band is drawn above the scene, as the console will show it. With
the **Door / trigger** tool, drag a thin area between the doorway and the old man, so the
player walks through it on the way to him. Name it *Thorns*.

Its **On entering** script runs each time the player steps into it. Click **+ Event**, then
**Variables**, then **Add to a variable**. Pick **health** as the **Variable**, and type
*-25* in **Add (negative to take away)**.

![The thorns, taking 25 health](../images/hud-03-thorns.png)

## 4. Points for a chat

Click **Select** (the arrow), then click the old man. His **When talked to** script already
has his line. Click **+ Event**, then **Variables**, then **Add to a variable**. Pick
**score**, and type *10*.

![The old man's script: his line, then 10 points](../images/hud-04-gardener.png)

The points come after the text box closes, because events run in order.

## 5. Play it

Press **Play**. The HUD is along the top: no points yet, three hearts and a full bar.

![The game with its HUD](../images/hud-05-playing.png)

Walk through the door and on to the old man. Passing the thorns takes a quarter of the bar.
Talk to him, close his text, and the score goes up to 10.

![After the thorns and a chat: 10 points, three quarters of the health left](../images/hud-06-scored.png)

## What you learned

- The **HUD** shows variables all the time: as numbers, words, hearts or other pictures, and
  bars. It redraws itself when they change, with no script.
- **+ Score**, **+ Lives as hearts** and **+ Health bar** are quick starts; **+ Text**,
  **+ Number**, **+ Bar**, **+ Icons** and **+ Picture** make any element.
- **Values to try** shows the HUD at other values, without changing the game.
- **Add to a variable** changes a value from a script; a negative number takes away.

Nothing happens yet when health or lives run out. The **Energy** and **Lives** kits in a
scene's **Add to the scene** do that: see [Scenes](../guide/scenes.md#lives). The
[HUD](../guide/hud.md) page has the rest: a scene's own HUD, hiding it, and showing an
element only while something holds.
