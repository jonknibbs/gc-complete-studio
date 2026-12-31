# Changes

The editor's Help, What's new shows the section for its version, once after an update. Each
version is a `## VERSION (date)` heading; keep the newest first.

## Unreleased

### Particles
- Sparks, smoke, dust and weather, drawn by the console without using up actors: a burst, an
  emitter that keeps going (and follows an actor), and weather over a whole scene.
- Twelve effects in the library: Spark, Hit, Explosion, Dust, Smoke, Fire, Sparkle, Splash,
  Confetti, Rain, Snow and Falling leaves.
- The Particles editor shows an effect as the console will draw it, over a scene of yours,
  while you change it. Its frames are drawn in the pixel editor or imported.
- Coins sparkle, beaten enemies leave a puff of dust, and a platformer's hero can land in one.
- The Particles meter and the build say when a scene has more than the console can show, and
  the CPU meter counts the time they take.
- A tutorial, "Sparks and smoke".

### Guessing the walls
- Guess the walls, in the Walls tool, works out a scene's walls from its picture and shows
  them over it. Click the cells it got wrong, then Apply. It finds thin platforms and ladders
  in platformers, and leaves doors open.
- A background's layers can say Walls or Not walls to help it, and walls can be kept with a
  background, for the next scene that uses it.
- AI agents can do it too, with `guess-walls`.

### Speed
- Every game runs lighter: about 3% of each frame less, and a little less for each actor.
- The CPU meter says how busy a scene keeps the console, and the scene's settings list what
  takes the time. The build warns when a scene may slow down, and names what to cut.

### Your own assembly
- A game can have routines of its own in assembly. Code, in the list on the left, has their
  files, with colours, line numbers, what each line costs, F12 to go to a definition and
  Shift+F12 to find uses. Files saved in another editor come back.
- The event Call routine calls one from a script, with up to eight numbers, and keeps what it
  gives back. Game settings and each scene can name routines the engine calls every tick, as a
  scene starts and as it ends.
- Play stops at a line you mark, shows the registers and steps a line at a time.
- A tutorial, "Your own assembly", and its game, `examples/echo`.
- `gcs asm` says how full each bank is, an overflow names the bank, and errors give the file
  and line they are in.

### Music and sound
- Fifteen tunes and 28 sound effects in the library, to hear and add from the Library view or
  as you make a new tune or sound.
- Sixteen ready-made instruments for the tone channels, from piano to accordion, and drum
  presets for the noise channel.
- A friendlier Music view: Space plays and stops, the tempo is in beats a minute, the bar and
  the time show as it plays, and clicking a channel's name chooses it.
- Record takes the piano's keys held with the mouse, and the computer's keys.

### Testing a real console
- `gcs hwlab` makes HW LAB, a cart of tests to run on a real Game.com from a flash cart. Its
  results show where the emulator differs from the console (`docs/hwlab.md`).

### Problems
- The problems list calls everything by its name: `actor "Old man" is off the scene`, not
  "actor 3". That goes for sprites, props, triggers, variables, scripts and settings, and for
  warnings as well as errors.
- Each problem and warning links to where it is: the thing itself selected in its scene, or
  the sprite, sound, script or settings it's about.
- Opening a sprite with a frame outside its picture no longer stops the editor.

## 0.5.0 (2026-12-24)

Games for two players, characters that notice the player, sword fights, a much bigger
library, and games made with an AI agent.

### Two players
- Two consoles on a link cable play the same game together: Wait for player 2, then a second
  player with their own buttons and stylus. Text, choices and menus answer to the player
  whose script it is, and Whose turn hands a script to the other. Samples are silent while
  two consoles are linked.
- Play two (Ctrl+F5) runs both consoles side by side in the editor. The keys play the console
  clicked last, and two game controllers play one each.
- A tutorial, "A game for two players", a two-player game in the quest example, and Sticks,
  an example that takes turns.

### Characters
- Patrols between two points and paths of up to 16, dragged on the canvas, and a movement
  that runs away from the player.
- Noticing the player: within a distance, or only in front, a character chases, flees,
  stands or moves another way, and runs a script. It gives up when the player gets away, or
  after a time.
- A Set movement event, and conditions for being near the player or having noticed them.
- Sword combat: an attack pose, a slash each way, a wait between swings, and enemies knocked
  back. The library's heroes and enemies have hurt and death animations, and the Lives,
  Energy and Enemy kits play them.
- New events: Stop hits, Hold the player still and Let the player move.

### The library
- 62 more sprites: characters, enemies, objects, collectables, effects and HUD pictures.
- New places: a beach, a desert oasis, a graveyard, a snowy wood, a shop and grassy hills,
  and a six-room dungeon whose doors join up as you add its rooms.

### AI agents and the command line
- An AI agent can make and change a game with you: gcs mcp connects one, and gcs project,
  library, check, play and guide do the same from the command line. It can play the game with
  no window to check its work.
- The editor shows an agent's changes as they arrive, each one undo step. The book has a page
  on it, "Making games with an AI agent".

### Play and the editor
- Play runs the full COMplete open BIOS unless you choose your console's BIOS dumps, even where
  the studio can find them. The BIOS button is now a menu with both, and a dumps folder you
  chose before is kept. gcs play does the same, with --bios dumps for the console's.
- Actors, objects, collectables, views and files have a right-click menu in the sidebar.
- Long events are cut short on their cards, so they don't stretch the panel.

### Fixes
- A crash while saving no longer leaves a file cut short, and a file that can't be deleted is
  reported.
- Undo in the status bar works while a build finishes.
- A game with more than 254 scenes says so, instead of reporting a compiler bug.
- The assembler no longer stops on wide spaces in an expression, or takes an escaped quote
  for the end of a string.

## 0.4.0 (2026-12-20)

Walking behind things, and walls drawn in shapes, copied and stamped.

### Depth
- In top-down and point-and-click scenes, characters are drawn in order of their feet: one
  walking up past another goes behind them, and in front from below. An actor's Depth can
  instead keep it always behind (a rug, a shadow) or always in front (a bird, a cloud).
- Scenery in front of characters: a prop, a stamp or a background layer can stand in front,
  with a foot line dragged on the canvas, so the player walks behind a tree or a table and in
  front of it from below. In platformers and shoot-'em-ups a layer can be always in front.
- Show depth tints what stands in front, the walking preview draws as the cart will, and the
  budget's Depth meter warns when a scene would cost too much.
- The library's trees, houses, furniture and pillars stand in front (library revision 3), and
  the adventure example uses them. A page on depth in the book, and a "Walk behind the tree"
  step in the library tutorial.

### Walls
- The Walls tool draws in shapes: a brush of 1, 2 or 4 cells, lines, rectangles (filled or
  an outline) and fills, each in the kind picked or rubbing out, each one undo step.
- Select walls to copy, cut, paste, flip, move and delete them, between scenes and games,
  and to carry the actors, triggers and areas on them too.
- Wall stamps: make one from a selection, or start from the presets (a room's outline,
  doorways, a platform, stairs, a one-way ledge, a ladder), and keep them in My library.
- In the background view, the wall grid over the picture whether or not a scene uses it,
  each kind of wall in its own colour, and the Walls tool there too.

## 0.3.0 (2026-12-20)

Adventures with objects and puzzles, a HUD that keeps itself up to date, and backgrounds
drawn in layers.

### Adventures
- Objects that stay where they were left, in every room: pick them up, carry them in a bag,
  put them down, and use them on people and things. Each use runs a script, and the object
  is kept, used up or swapped for another. Objects are in the sidebar and on the canvas.
- The bag: how many the player carries, what happens with full hands, and its menu, opened
  with B in every scene in one click. With the stylus, a tap talks, picks up, uses or opens
  the bag.
- The puzzle check warns about an object that can never be got, or a use that can never
  happen.
- Collectables, such as coins, gems and stars, counted across the world in every kind of
  scene. They are grouped by kind in the sidebar, and a kind's settings change every one
  placed. New kinds come from the library or from any of your own sprites.
- A room's name at the bottom of the screen, hazards, energy, and a fixed jump for
  arcade-style platforming.
- An example adventure, a tutorial ("Items and puzzles") and a page on objects in the book.

### The HUD
- A HUD for the score, lives as hearts, a health bar, the key being carried: text, numbers,
  bars, rows of pictures and pictures, each showing a variable. The console redraws each
  part by itself when its value changes, so no script prints it.
- The HUD view lays it out by dragging, with values to try. It goes in a band at the top or
  bottom, or over the scene; a scene can show the game's HUD, its own or none.
- Show the HUD and Hide the HUD events, and parts shown only while something holds.
- The kits (lives, energy, coins, keys) use the HUD. A tutorial ("Score, lives and health")
  and a page on the HUD in the book.

### Backgrounds and text
- Backgrounds in layers: draw, stamp, erase and move on one layer without touching the
  others, and hide, lock, reorder, merge and rename them. Stamp layers keep each stamp as
  something to move or remove later. The library's backgrounds come in layers. Layers cost
  nothing on the cartridge.
- Text and menus in a box: Print text and Menu can put their text on a panel with a border,
  so it reads over any background. A room's name and the bag's menu are boxed by default.

### The library
- My library without a game: New for My library makes a sprite, background, music or sound
  for it in a window of its own, and Edit in My library changes one of yours.

### Fixes
- Duplicating a scene with collectables made a game that wouldn't build.

## 0.2.0 (2026-12-19)

A library of art and ready-made pieces to start from, and new ways to paint backgrounds.

### The library
- A library of characters, enemies, objects, collectables, effects, backgrounds, scene
  templates and stamps, all drawn for the Game.com's screen and free to use in any game
  (CC0: no credit needed).
- The Library view shows it all as cards, with a search. Click a card to see it large,
  walking in every direction, with what it costs, then add it to your game or place it in a
  scene.
- Ready-made actors with their scripts: a key, a locked door, a slime that patrols and a
  shopkeeper. The Actors list's + places one in the scene you have open.
- New game can start from the library: a top-down game, a platformer, a shoot-'em-up or a
  point-and-click game that plays at once.
- The shelf: art kept in your game's folder without being in the game, costing nothing
  until you use it. A game from the library comes with the rest of its art on the shelf,
  and imported pictures land there too.
- My library: your own sprites, backgrounds, music, sounds, stamps, scenes, actors and
  scripts, kept in one folder and shared by all your games. Save to My library puts one
  there, and a game using an older copy can update it.
- Each kind's + in the sidebar offers the library's pieces of that kind.

### Scenes
- Props: pictures placed in a scene that need no script and use no actor slot. Pick one
  beside the canvas, or drag a sprite onto it. Props can be solid or animated.
- Make it a prop and Make it an actor turn one into the other.

### Painting backgrounds
- A palette of stamps beside the picture: your game's, the library's sets (outdoors, cave,
  dungeon, indoors, castle, houses, platformer ground and more) and My library's.
- Stamps can have variants, so a field of grass doesn't look tiled, and walls, so stamping a
  rock or a fence in a scene's background makes it solid too.
- The pattern brush paints a ground pattern that never shows a seam.
- The terrain brush paints paths, ponds, hedges, rock faces, rugs and more in any shape, with
  their edges and corners drawn for you. New terrain makes your own from any pattern and
  an edge.

### The editor
- Help, Check for updates, and the editor looks for a newer version by itself at start,
  at most once a day (untick Check for updates at start to stop it).
- Many fixes from watching new users make their first game.

## 0.1.0 (2026-12-17)

The first version.

### Making games
- Scenes for walking around, platformers, shoot-'em-ups and point-and-click, with walls,
  doors, characters that talk, move and fight, and kits to add common things in one go.
- Scripts made of events, with variables, flags, saves and passwords. Saves last when the
  console is switched off and on, and a game asks before erasing the console's phone book.
- A pixel editor for sprites and backgrounds, with animation, and import from PNG, JPEG and
  Aseprite.
- Music and sound effects on a score, a piano roll or a tracker; MIDI import and export, and
  a MIDI keyboard to play and record.

### Trying them
- Play runs the game beside the editor, with its sound, a live watch of its variables, a
  script trace, pause and a frame at a time.
- The studio's own open BIOS: no Game.com BIOS needed.
- Export makes a cart (.tgc) for emulators and flash carts.

### The editor
- Dark and light themes, sizes from 80% to 150%, keyboard shortcuts for every command and
  Go to anything (Ctrl+K).
- The window and its panels open as they were left.
- The start screen shows a picture of each recent game.
- Character and Door at the top of a scene's Add to the scene menu.
- Game settings sets the cartridge icon from any picture, and a new game starts with one.
- Duplicate a scene, script, tune, sound, sprite or background from the list on the left.
- Messages about what just happened show in the status bar, out of the way.
- Recovery of unsaved work after a crash.
- Drop a project, a picture or a MIDI file on the window to open or import it. Opening a
  project that's already open in another window brings that window forward.
- A portable zip: unzip it anywhere and run gcstudio.exe.

### For programmers
- `gcs`, the command line: build a studio project, check a cart's header and security bytes,
  and write the open BIOS for other emulators.
- An assembler for the Game.com's CPU (`gcs asm`), with macros, far calls across banks and the
  cartridge header and icon; it also reads Tiger's ASM8521 syntax. `gcs img` packs pictures
  for assembly games.
- Starfall (`examples/asm/starfall`), a small game written by hand, and the assembly guide
  that works through it (`docs/assembly.md` in the repository).
