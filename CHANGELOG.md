# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Marsa: what they will notice, in plain words. Up to 0.4.0 the program was Smooth.

## 0.8.8

### Better

- The key for the words of the song is always next to the title of the large song. The first click tells what is sent and turns them on; after that it
  says whether Marsa is still looking, has found none, or could not reach LRCLIB, with a key to try again. Until now it stayed away without a word.
- Scroll through the words with the wheel, and click a line to go there. After four seconds they are back at the line that is sung. A click does
  nothing where the player cannot be moved, as in Apple Music.
- The words move like one sheet. A line grows and lights up as one piece and keeps its words in the same rows, new ones come up from below, and the
  old ones go on upwards while they fade. Until now a long line was broken anew on its way, as if the page was loaded again.
- Where the times are most likely those of another recording, the words are shown as text to scroll through, marked "Without timing", instead of
  running at the wrong moment.
- Music without words says so, if LRCLIB knows it.
- A screen reader can read the words also where the player cannot be moved.

### Fixed

- Long English lines no longer stick to the left while the short ones are on the right, when Marsa is in Arabic.
- A pause in a song shows one note, not several below each other.
- The words no longer run ahead in videos with a longer beginning than the album, where LRCLIB has the times of both.
- A song no longer gets the words of another one that is only called like the singer.

## 0.8.7

### Fixed

- A game in full screen with a lower resolution than the screen, such as PAYDAY 2 at 1024 x 768, is no longer thrown back into a small window
  by the bar. The bar now adapts to a new resolution only after the game.
- An app chosen from the bar over a game such as BioShock 2 no longer opens behind it while the game stands still. The game is minimised first.
- The three dots next to an open Start show the rest of your apps over a game too. The bar used to vanish with Start.

## 0.8.6

### Better

- A wireless mouse, keyboard or headset on its cable says that it is charging, and is no longer shown in red.

### Fixed

- Attack Shark mice keep sending the number from before the cable while they charge, so Marsa showed an old one. It now says *Charging*
  instead, and the right number is there a few seconds after you unplug the mouse. It can take up to five minutes until Marsa notices the cable.

## 0.8.5

### New

- Login codes from your mail show up in the pill, from Gmail, iCloud and Yahoo. It is off until you type your address in the settings, under
  *Notifications*. The page for an app password then opens; copy the new password, and Marsa does the rest. Google and Apple want 2-step
  verification for this. Outlook does not let programs in this way, so it is not there yet.
- Marsa reads new messages only to find a code, changes nothing in the mailbox and keeps no message. The app password opens your whole mailbox, so
  it stays in the Windows vault, and Marsa takes the copied one out of the clipboard and of the history Windows keeps of it.
- The pill says who joins or leaves your Discord call. When only you are left, it says so and offers to leave. It knows this only while the
  server of the room is the one open in Discord. Turn it off in the settings, below *Voice call*.

### Better

- The pill says who a login code is from. A code also shows up when it comes from an app you have muted, and once more when you leave a
  full-screen window that hid it.
- Login codes leave the clipboard list of Marsa after 15 minutes and are not written to the disk, unless you pin them. Those that older versions
  kept on the disk are removed.
- A pinned app from the Microsoft Store, such as Claude, opens again after it was updated, and its window joins the pinned icon instead of
  getting a second one at the end of the bar. Pins that broke this way repair themselves. An app you hid from the bar stays hidden,
  and an icon you chose stays with its app. Thank you @YeahMah!
- After a restart your apps open one after the other, each when the one before is there, so the computer stays quicker meanwhile.
- A click on a notification opens what it is about, when the program says where that is.
- The panel of a Discord call tells who has also stopped listening from who is only muted.
- *All settings* is always in the same place when you right-click the bar or a panel.
- Should Windows stop handing its keys to Marsa while the computer is very busy, Marsa asks for them again by itself.

### Fixed

These come from [Smooth](https://github.com/fursonek/smooth) 0.5.0 and 0.6.0. Thank you to its author and to Daksh Rawat, Yash Rawalkar, Rudy Mizrahi Celekli, Samuel M,
9050nasser, aakashmutum, D666 and Xiasts!

- A click on a notification always brings its program forward. It was minimized before when it was already in front.
- Events made in other time zones show at the right time.
- Events that repeat only in some months or on weekdays, every other week, or on extra dates show on the right days. Those that give their length have one.
- Start opens only when the Windows key was pressed alone, not after a shortcut with Ctrl, Alt or Shift.
- "Run as administrator" keeps what a shortcut hands to its program.
- A copy of more than 500 files is kept whole, up to 2000. Larger ones are left out of the list.
- Marsa joins WPA3 and older WPA networks, and picks the right adapter when there are two.
- The brightness of a laptop screen is right on battery and on the charger.
- Previews of windows come back after the graphics driver was reset.

## 0.8.4

### New

- The search converts currencies: “100 usd to sar”, “$20 in euro”, “100 دولار بالريال”. It is off until you turn on *Convert currencies* in the settings,
  under Start and search, or choose that right in the search. The rates of the day come from Exchange Rate API, which does not learn what you type.

## 0.8.3

### Better

- When another program holds the file of Marsa during an update, such as the antivirus, Marsa keeps trying for some seconds. If it still does not
  work, it says what was in the way and offers the installer.

## 0.8.2

### New

- Downloads of your browser show in the pill while they come in, and it says when a file is there. Click for the list and the folder.
- The words of a song, in time with the singing. A key next to the title of the large song shows them in place of the cover. That sends the title and the artist to LRCLIB, so it is off until you
  turn on *Words of the song* in the settings, under Music.
- After a restart Marsa can open again what was open, and put the windows where they were. It is off until you choose it in the settings,
  under *Last session*: always, or after a question.
- The pill says when something in your calendar is due, at the start or 10 minutes before.
- The time in other cities, in the calendar. Choose them in the settings.
- A stopwatch: type “stopwatch” in the search.
- The search converts units: “10 km in miles”, “72f to c”.
- Point at an app on the bar and its volume is right above its windows, if it makes a sound.
- Choose the microphone in the quick settings, next to the output. The night light has a tile there too.
- When you talk in a Discord call while muted, the key of the microphone gets a red ring and says so, for a few seconds and at most about once a minute.
  It only goes by how loud your microphone is; nothing is recorded. Turn it off in the settings, below *Voice call*.

### Better

- The wheel of the mouse only scrolls now. It no longer changes the volume over the pill and the clock.
- The small pill of a Discord call has a key to stop hearing the others, right beside the one that mutes you. Folded to a circle, it shows
  which of the two is off.
- The large song is new: the whole cover in a frame, on a calm colour taken from it. The song to go back to looks out from behind. Point at it for its
  name, click it and the two trade places.
- Its cross is on the cover now, when you point at it. *Clear cover* and the settings are in the menu of a right click.
- Next to the title you choose where the sound comes out. In a clip, two keys go back and forward 10 seconds.
- A song in a browser can be repeated too: Marsa sends it back to its beginning.
- In the small song as well, the one to go back to looks out from behind the cover now, in place of the row below.
- The words are found for many more songs, also for videos with long names, in Arabic and in Latin letters. A remix or a concert
  gets the words of that very recording, in time with it.
- The ring that lights up while others talk in a call can be turned off in the settings, below *Voice call*.
- A Discord call shows on the bar about a second after you join, instead of up to five.
- The settings are sorted anew. Music has a page of its own, *Home panel* is now *Pill*, and the agents of T3 Code are with the limits under *AI*.
  What belongs to another setting sits in the same card, right below it. *Remember what I copy* is under Pill; Privacy leads there.
- The number of notifications that wait is beside the clock. A click shows them.
- Alt+Tab can be a list with a large picture of the chosen window. Choose between it and the grid in the settings.

## 0.8.1

### New

- Close the page a song plays from without going to the browser: point at the song in the Home panel and click the cross in its corner. On the
  large song the cross is always there. Only that page closes. If it was the last one, the browser closes too. A minimized Edge does not show
  its pages to other programs, so there Marsa brings the window up instead.
- If the page asks whether you want to leave it, as YouTube Music does, Marsa answers for you. Any other question, such as one about a download,
  is left to you.
- When Marsa is not sure which page the song comes from, it asks before it closes anything.
- *Licences* in the settings, under About, shows what Marsa is made from and under which terms.

Thank you @YeahMah for the cross on the song!

## 0.8.0

### New

- Click the cover of what is playing and the song takes the whole panel: the cover from edge to edge, melting into its own colours.
  Click it again to go back. Shuffle and repeat are there too, for players that have them.
- Music and a timer no longer fight over the pill. While both run, it parts in two: the song keeps its pill, and the timer gets a small one
  beside it. They join again when either is over. Click one to open it, and the other waits next to it as a circle: click that to change over.
  Nothing else leaves the bar for it; the title of the song makes room.
- The timer has a panel of its own there, with the time in large digits. Point at the ring in the small pill to pause.
- In a Discord voice call the pill parts in two as well, song or no song. The small pill has a key that mutes your microphone in Discord, and a
  ring that lights up when somebody can be heard. Click it for the call: the room, who is there, and keys to stop hearing it or to leave.
  It stays right while Discord is minimized or behind other windows. If a timer runs beside a song, its time takes the place of the artist
  until the call is over. There is nothing to set up and nothing to sign in to: Marsa reads the window of Discord like a screen reader does.
  To do without it, turn off *Voice call* in the settings, under Home panel.
- While somebody talks in the call, the music gets quieter by itself and comes back when they are silent. One slider in the panel of the call
  sets how loud the call is beside everything else, for any headphones. Neither changes the volumes you have set in Windows, and both end with
  the call. To leave the music alone, turn off *Quiet the music while others talk* below *Voice call*.
- Browsers hand out only a tiny cover. Click *Clear cover* on the large song and Marsa looks for a sharp one, for this and every other song.
  It sends the title and the artist to the search of Apple and of YouTube, so it is off until you ask for it.
- The panel opens the way you left it, with the song large or small. To always open it small, turn off *Remember the size of the song* in the
  settings, under Home panel.

### Better

- Play something in another app or browser, and what was playing before pauses by itself. It waits in a row below the new one, which says when
  it goes on. Click the row to go back to it right away. This takes the place of the row of icons next to the title.
- A song that was paused for a clip goes on by itself when the clip ends or its page is closed. If you start another song instead, that was
  your choice, and the first one only waits in its row. After more than 15 minutes it only comes back to
  the pill and waits for you to press play.
- Marsa tells music from clips. Pause a clip yourself, and the pill shows the song you had on before it, ready to go on with one click, even
  if you had paused that song first.
- Pause a clip and turn to another tab or another program, and the song it had interrupted goes on after two seconds. As long as you stay on
  the page, to read the comments for example, it stays quiet.
- Pause right from the pill: point at the music there and the wave turns into a pause key.
- Switches, choices, the tabs of the Home panel and the chosen day of the calendar glide to their new place instead of jumping there.
- The descriptions in the settings are easier to read, and Privacy tells what clear covers send.
- To go to where a song plays, click its title or its artist. The cover itself now makes the song larger.
- A screenshot flies into the pill once, not twice.
- Menus of apps in the background open next to their icon. Those of Xbox, TranslucentTB and others that ask Windows where their icon is
  opened at the top of the screen.
- In a full-screen game the Windows key opens the Start of Marsa, never the one of Windows as well. Every other key is still the game's.
- The card of a screenshot, and the windows of an app, stay open while you go to the menu of a right click.
- Your apps stay on the bar next to Start and every other open panel, as many as fit. They used to vanish from it all at once.
- A program that was updated shows its new icon by itself.

Thank you @YeahMah for the Windows key in games, the card of a screenshot that stays, and the icons of updated programs!

## 0.7.2

### Better

- When the timer or focus is over, a clear alarm rings once. Before, it was the short sound of any other alert. It can be turned off in
  the settings, under Home panel.
- Windows can be closed right from Alt+Tab: point at one and click the cross in its corner.

### Fixed

- The colour of the bar and the blurred wallpaper behind it follow a new wallpaper at once.

## 0.7.1

### Fixed

- Quick settings stay open when you right-click an app in the background. Pick something from its menu, such as Exit, and go on to the next.
- An app in the background that shows no menu of its own at a right click, as ChatGPT sometimes does, now gets one from Marsa to end it.
- The icon of an app that was ended goes away at once, not after up to two seconds.
- Menus of apps in the background no longer stay on the screen when you click on Marsa, and Marsa no longer comes in front of them.

## 0.7.0

### New

- Click the cover or the title of what is playing to go to where it plays: the app, or the very tab of the browser. The corner of the
  cover shows which app it is. If it could be more than one tab, Marsa asks.
- When more than one app has something to play, their icons are next to the title. Click the one you want to control.

### Better

- Settings open where you are. The gear of the pill's panel leads to the settings of that panel, and a right click on the weather, the
  clock, a notification, the memory or any other part of the bar offers the settings of just that, with its row pointed out. The same goes
  for an empty spot in an open panel and for the Start button. What can be taken off the bar can be hidden from the same menu.
- The format of the clock and the first day of the week are now next to the calendars and the weather, and the GitHub user name is next to
  its island.
- The clock now opens the calendar, and the pill opens the rest: music, timer, stash, to-dos and notifications. Before, both opened the
  same panel. A to-do with a time still becomes an event, and the calendar opens to show it.
- The panels of the weather, memory, processor, disks, network, AI limits, GitHub, screen time and wallpaper grow out of their place on
  the bar, as quick settings always did. Before, they appeared above it, and off to the side when another panel was open.

## 0.6.3

Fixes from [Smooth](https://github.com/fursonek/smooth) 0.4.1, which Marsa is built on. Thank you to its author and to sakazux, sh-ayu,
pyrosensei, pabloescobar-reborn, sivasaiboggu and MortezaFp!

### Fixed

- Marsa no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer, which could make it hang.
- Turning off *On every screen* from a side screen no longer makes Marsa crash.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Point at a name in Start that is cut short to read all of it.
- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

## 0.6.2

### Fixed

- With *Start with Windows* on, Marsa is there right after signing in. Before, it waited for its turn behind the other programs
  that start with Windows, which could take minutes.
- The light under the pointer has the shape of what it lights: whole rows in the settings, notifications in the pill, and a few
  smaller buttons. The keyboard language sits in the middle of its button, in Arabic too.

### Better

- Marsa remembers your apps and their icons, so Start is complete the moment it opens, right after signing in too.
- With *Start with Windows* on, the Windows taskbar stays hidden between two sessions, and no longer shows up before Marsa.

## 0.6.1

### Better

- Start shows the apps you pinned in the Start menu of Windows, in the same order. Before, it showed those of the taskbar. If you
  already changed the pins of Start in Marsa, yours stay.

## 0.6.0

### Better

- Disk, memory and processor share one island. Each ring opens its own details, and the cards on top switch between them. A number
  shows up next to a ring that needs a look. If you prefer them apart: *Settings → Bar*.
- Batteries of wireless devices no longer need the Wireless Battery program. Its readers are now part of Marsa, with keyboards and
  controllers too. If you only had it for Marsa, you can remove it.

## 0.5.0

### New

- The program is called Marsa, and speaks Arabic from right to left. Polish is gone.
- A button on the bar shows the language you type in and changes it. It follows Alt+Shift too.
- Batteries of wireless mice and headsets, and the limits of Claude Code without connecting anything.
- Restart, shut down and sign out from the search ask once more. A file held over an icon brings its window up.

### Better

- Maximised windows stay off the bar.

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
