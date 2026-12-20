# The HUD

The HUD (heads-up display) is what the player sees all the time: the score, lives, a health
bar, the key they're carrying. Each part shows a variable, and the console redraws it by
itself whenever the variable changes, so no script prints it. The tutorial
[Score, lives and health](../tutorials/score-lives-and-health.md) makes one step by step.

## The HUD view

Click **HUD** in the sidebar. On the left is the console's screen with the HUD on it, over a
scene picked in **Behind it**. On the right are the HUD's settings, then its elements, then
the settings of the element selected. Click an element on the screen to select it, and drag
it to move it a pixel at a time. One drag is one step to undo.

**Where** says where it goes:

| Setting | What it does |
|---|---|
| **Place** | **A band at the top** or **at the bottom**: a strip of the screen the scene isn't drawn in. Or **Over the scene**, drawn on top of it |
| **Height** | The band's height: 8, 16, 24 or 32 pixels |
| **Paper** | The band's shade, from white to black |
| **Shown in scenes of these types** | Only in platformers, say. None ticked: every type |

A band costs almost nothing to keep up, whatever the camera does, so it suits a scrolling
scene. Over the scene leaves the whole screen to the game, but each element is drawn again
whenever something moves under it, so it suits a screen that doesn't scroll.

## Elements

**+ Score**, **+ Lives as hearts** and **+ Health bar** are quick starts. Each makes its
variable if the game hasn't got it (`score` at 0, `lives` at 3, `health` at 100), and the
hearts come from the library. The rest make an element of each kind:

| Element | What it shows |
|---|---|
| **+ Text** | Words, with `{$name}` for a variable's value: `KEYS {$keys}` |
| **+ Number** | A variable in a set number of **Digits** (1 to 6), with zeros or spaces before it |
| **+ Bar** | A variable **Out of** a number or another variable, as a bar: its **Length**, **Thickness**, the side it **Fills from**, its **Full** and **Empty** shades, **A border**, and **Segments** to split it into steps |
| **+ Icons** | A variable as a row of pictures, **At most** so many, with an **Empty picture** for the rest (hearts, full and empty); **Counts halves** makes each picture two. Or **One picture, the number beside it**: a coin and how many |
| **+ Picture** | A sprite's frame, drawn as it is: a label, a frame round the band |

Every element has an **Id**, which Show the HUD and Hide the HUD use. **Shown at the start**
unticked hides it until an event shows it. **Only while** gives a condition, checked each
tick: `key.carried` shows the key's picture only while the player has it. **Up** and
**Down** change its place in the list.

Text and numbers use the console's capitals font and are 8 pixels tall. Pictures are drawn
with their see-through pixels showing the band or the scene behind them.

## Values to try

Under the screen, **Values to try** has a slider for each variable the HUD shows, so you can
see the hearts empty or the bar half full. They only change the HUD view: the game starts
each variable at its own starting value. **Back to their starting values** puts them back.

## Scenes and the HUD

The game's HUD shows in every scene of the types it's shown in. A scene's inspector has a
**HUD** choice:

- **The game's** (the default).
- **None**: a title card, a cutscene or a map screen with nothing on top. The cards made with
  **+ Scene** start with none.
- **Its own**: a HUD for this scene alone, starting as a copy of the game's. It may show the
  scene's own variables too.

**Edit the HUD**, beside it, opens the one the scene shows. The scene's canvas draws the band
above or below the scene, and a HUD over the scene on its first screen, as the console will.

## Events

**Show the HUD** and **Hide the HUD**, under **Text**, show and hide the whole HUD, for a
cutscene say, or with **What** one element. A hidden element leaves the band's paper, or the
scene, in its place.

## The kits

The scene kits use the game's HUD. **Lives** shows hearts, **Energy** a bar, **Coin** the coin
and how many, and **Key** the key and how many. If the game has no HUD, the first one makes one:
a band along the top, or in a point-and-click scene a HUD over it.

## Limits

A HUD has at most 16 elements: each value in a text, and the number beside an icon, count as
one more. It has at most 144 bytes of text and pictures: a character takes 1, a picture 7, and
a bar or a row of icons 13. Elements can't be over each other, and must be on the screen and
inside the band. The status bar's **HUD** meter shows how much of this the fullest HUD uses.
The build names any element that breaks a rule, and the HUD view says so above the screen.
