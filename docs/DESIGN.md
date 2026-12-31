# How Marsa works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
gear     batteries of wireless devices, from the Wireless Battery project
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- What shows a choice or a state (the knob of a switch, the raised cell, the chosen day) is not painted but declared with `Ui::slide`. Its shapes are visuals
  above the page with their text on top, so they glide, and a new page takes over where they were. Text of another ink for its ground is clipped
  to the shape (`inlay`), so it changes exactly where the shape is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.

An update often puts a new program in the place of the old one, and nothing in the list of apps tells. So Marsa remembers which file each icon came
from, when that was written and how long it is. It looks at those files when Start opens and at the one of a program that starts, and reads only the
icons whose file is different. A change to the shortcuts of the Start menu, which Windows announces, has all of them read again.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Under heavy load Windows may still pass over the hook, or remove it. Nobody tells us, so it is put in again after a game, after the apps of the last session
were opened, and whenever the Start menu of Windows comes to the front. Those apps are opened one by one, each after the window of the one before.

A game in full screen gets every key but the Windows key on its own. Left to Windows, that one would open its Start menu, which takes the game out
of the front, so we would come back and the next press would open ours as well. Where we do not see the keys, over a program that runs as administrator,
it opens all the same; then the next press goes to Windows, which closes it.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `marsa --restore`) finds the file.
   When Windows shuts down and Marsa starts with it, this is done on purpose: Explorer remembers that its taskbar hides itself, so it is not the first
   thing to be seen at the next sign-in.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
A second copy of the program (`--strip`, gone at once) says where the strip is: Windows hands the rectangle over in shared memory, but only
between two processes, and the first `Shell_TrayWnd` it finds is our own.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- There can be two pills (`Island::Twin`), when `State::split` says so. The second one is in no order of the settings: `layout::islands` puts it
  at the end of the first. `Ctx::folded` names the one that is only a circle: the other one of an open panel, or the second pill when its full
  width would cost somebody a place on the bar. It lies below the first while it comes out or goes back (`Surface::part` and `join`).
  Meanwhile one outline goes around both (`compose::Liquid`): its frames are worked out ahead from the springs of the two, and the glasses only show
  what they hold. The surface that shows the timer stays with it, so it is the pill at one time and the second pill at another.
- `State::twin` says whose the second pill is. A call always has it, so a timer beside a song and a call is told in the line of the artist.
- `platform/discord.rs` reads the call from what Discord tells screen readers, and `core/discord.rs` knows where in that list things are. It goes by the
  names of classes, which are the same in every language but may change with a new Discord: then there is no call to be seen, never a wrong one.
  The window is only read while Discord has its sound open. Keys are pressed through the old `IAccessible`; the patterns of UI Automation
  do the same, but bring Discord to the front. Whether somebody is heard is the level of Discord's sound, so nobody can tell who it is.
- Around a call `audio::Mixer` makes programs quieter through the volumes of their channels, a factor on top of the volume in Windows, which stays what
  it was. The level Discord reports comes before both. Windows remembers these volumes too and shows them nowhere, so the programs that were lowered
  are in `lowered.txt` until they are put back: after the call, at the end, or when Marsa or the program itself starts again.
  `core/mix.rs` decides how loud, and tells people who talk from a fan next to them.
- Whoever talks while muted is noticed by the level of the microphone itself, which Windows gives without recording. `mix::Unheard` wants words that
  fill most of a second or more, so that keys do not count, and nothing counts while the others are heard: they may come out of loudspeakers.
- Who comes and goes is seen by reading our room alone every two seconds, a fiftieth of a second each; the whole window follows every ten. `discord::Company`
  tells of a change when two looks agree, and keeps quiet about what happened while nobody looked, except that nobody is left.
- An open panel takes places from the apps before anybody has to leave: as many as fit stay, and the rest is behind *More*, which then closes the panel.
  Over a game the bar keeps the keyboard and stays until the pointer leaves it; only then does the game get it back.
- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Marsa listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Where the music comes from

Windows says which app plays, but not which tab. `platform/tabs.rs` reads the names of the tabs through UI Automation, and never goes into a page:
pages draw tabs of their own, and reading them costs the browser a lot. `core/tabs.rs` decides by the title and by what Chromium adds to a tab
that can be heard.

Many pages take the title away once they are paused. So the tab is looked up once when a song begins, and only its id is kept, in memory. If it
could still be more than one, Marsa asks; if none fits, only the window comes forward.

The cross on the song closes that tab and no other. The browser gets `APPCOMMAND_CLOSE`, which it also takes while it is minimized; it is for the tab on
show, so that is chosen first and the old one afterwards. Marsa answers when the page asks whether to leave it, as YouTube Music does, but no other
question, such as one about a download. Chromium ignores an answer that comes sooner than a double click, so this
takes most of a second.

What was written on a closed page may be lost. So only one that surely has the song is closed right away: the title is in its name, and it can be
heard or is a page for music. Otherwise Marsa asks, even if there is only one.
Edge tells of no tabs while it is minimized; then only its window comes forward.

Each player is listened to for its title and cover, because those behind show theirs too; where the piece is matters only for the one in front.
When one starts, it comes to the front and the others are paused. What was playing before Marsa started is left alone.
Those that were paused go on when the one they made room for is over: its session is gone, or it stopped at the end of its piece. Chromium takes the
session away in both cases, so the clock tells them apart (`Held`): after an end the next video has ten seconds to follow, after a page was closed two.
Only a clip is an interruption. Whoever starts another song has chosen it, so what waited is only offered (`Held::music`).
After a quarter of an hour nothing starts by itself any more: what waited only comes to the front.

A pause by hand is not an end. What was playing before then comes to the front, but does not start. A pause of less than 350 ms does not count,
because players pause for a moment between two pieces. After a pause from Marsa itself nothing moves until the pointer has left (`Cmd::Settle`),
or the key would belong to another song at the second click. What an app started from Marsa replaces is not held: that was a choice, not an interruption.
Windows does not say what is music: browsers call everything that. `Song::musical` goes by the artist, which a page like TikTok leaves empty, and
by the length. A clip that is paused makes room for the last song of the past hour, even if nothing was interrupted; a song never does for a clip.
Whoever turns away from the page of a paused clip is done with it, so then the song goes on by itself (`Held::turn`). The page is known by the title of
the window in front, without asking the browser for its tabs. Some pages pause by themselves when they are out of sight, which counts as well;
a clip that is paused from afar later on does not.

At most one other player is shown, below the first, and none that has been paused for an hour. Tabs of one browser are one player to Windows.

If another page of the browser was paused before, the session stays and shows that one again; another title by
another artist, then, means the page is gone too.
Windows hands out the current session as an object of its own, not the one from its list, so the two are told apart by the app.

Music looks the same in the pill, on its card and on the whole panel:

- Colour is for what plays: the wave, and how far the piece is. What is paused has none.
- The key that plays and pauses is one (`bar::play_key`): a quiet disc, and only the sign on it changes.
- Signs on a cover are white on a dark disc or shade, whatever the theme.
- What waits is in the dim ink, and its button looks like any other.

The covers are pictures of their own (`Drawn::Cover`), not part of the page. When the song grows to the whole panel, or back, the page
is a new one, but it takes the covers over from the old one, so they set out from where they are. A cover is painted once, at the larger of
its two sizes, and scaled there by the compositor.

The large song (`views/song.rs`) lies on one colour of its cover, made dark enough for white ink (`ground`); nothing is written on the cover but the
name of the song to go back to, on its own shaded cover. That one looks out from behind the cover in front. Both are the same sprites before and after
a click, so they trade places. Square covers get a taller panel than the pictures of videos. The words have the same panel, so the keys stay in place.

Chromium hands covers to Windows at 150 pixels, too few for that. If the user wants it (`clear_covers`), the title and the artist go to
Apple's search, and the cover of the song it finds is used. `feeds::cover` accepts one only if the names agree. Apple writes Arabic names in Latin
letters, so there the consonants are compared. What Apple does not have is mostly an ordinary video. YouTube has the picture the browser made
small, so `feeds::video` looks for the video on its page of results, by the same title and the same channel. Both are asked at once: the picture
of the video is shown as soon as it is there, and gives way to the cover of the song if there is one. Older videos have that picture only
at 480×360 with black bars, which `Pixels::without_bars` takes off.

## Login codes from mail

`platform/mail.rs` keeps one connection to each mailbox (IMAP over TLS, with the encryption of Windows) and sleeps until the server speaks up (`IDLE`).
Only messages that come while it watches are fetched, not more than their first 150 KB, and the mailbox is opened read-only. The words stay on that
thread: `core/mail.rs` turns a message into text, `codes::in_letter` finds the code, and only that and the sender go on. A wrong code is worse than
none, so it wants a word for codes beside the number, and a letter that is about signing in.

The password is one the provider makes for a single program, kept in the Credential Manager. Signing in through the browser was left out: Google
allows it to an unchecked program for 100 people, ever, and the check costs money every year. Outlook takes nothing else, so it needs Marsa to be
registered at Microsoft first. The work is in the browser, so the steps are beside it: `Pill::Mail` says what comes next, and its panel `What::Mail` says how and takes the next address. A password that was just made may be refused for some seconds, so it is tried for more than half a minute before the pill says so. 2-step verification comes up only when the page turns somebody away. Google's pages open for the address that was typed, not for the first account of the browser. While a mailbox waits for its password, for ten minutes at most, `copied` takes sixteen letters in the right groups
from the clipboard, empties it, and keeps them out of our history and that of Windows.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Marsa has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Marsa ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

Programs decide themselves where their menu opens, and Windows only answers when they ask where the icon is. Explorer's answers are about its
hidden taskbar, so Marsa answers: `Shell_NotifyIconGetRect` gets the place of the icon that was clicked, or the end of the bar for one that was
not, and our invisible `Shell_TrayWnd`, with a `TrayNotifyWnd` inside, stands where the icon is for programs that measure those windows. The
second answer of `Shell_NotifyIconGetRect` is the size of the icon, not its other corner.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. If that ever stops working, the icon of the app
is shown instead.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Marsa does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. Marsa looks 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `marsa.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but it can be renamed. So:

1. The download goes next to the program as `marsa.new.exe`, and has to answer `--version` with `Marsa x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. The program is renamed to `marsa.old.exe`, the new one to `marsa.exe`.
   A file that somebody else holds, such as a virus scanner, is tried again for 10 seconds. After that the program is where it was, and the window
   says which file it was and offers `Marsa-Setup.exe`.
3. `marsa.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
4. The new copy deletes `marsa.old.exe` once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

GitHub answers “not found” for a repository that is not public. In that case Marsa asks `gh`, GitHub's own command line tool, if it is installed;
it signs in by itself, and Marsa never sees a token.

## Files

In `%LOCALAPPDATA%\Marsa` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `apps.json`, `icons.bin` | all apps, pins and icons as they were last time, to begin with; read anew 8 and 60 seconds after the start, icons also when their program changes |
| `timer.json` | there only during an update: the timer that was running |
| `update.json` | which version ran last, and which one you have been told about |
| `licences.txt` | written when you open the licences from the settings |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `marsa --try` starts beside the taskbar and takes no keys.
- `marsa --render <view> out.png [light] [ar] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `calendar`, `todo`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `twin`, `timer`, `bar-twin`, `call`, `call-muted`, `call-deaf`, `call-timer`, `call-panel`, `bar-call`, `bar-came`, `bar-left`, `bar-few`, `bar-alone`, `update`, `updating`…
- `marsa --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures are put together from these.
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.
