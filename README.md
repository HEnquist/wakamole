# 🥑 wakamole

**No naps at work. This also applies to laptops.**

Your laptop is like a lazy cat.
It has found a warm spot, and the moment you look away it is curled up asleep on top of your
half-finished render.
Wakamole is the friend who keeps poking it.
Like `caffeinate` on macOS, but you can dip a nacho in it.

It works the same on Windows, Linux and macOS.
Handy, since you don't remember which laptop this is, and after all that coffee your
eyes won't hold still long enough to tell.

> **The serious bit.**
>
> Wakamole keeps a machine awake while something is running.
> Operating systems (or on Linux, the desktop) decide when to sleep by watching the keyboard and mouse.
> After a set time without any input, the machine goes to sleep, no matter how hard it is working.
> A long build, a big download or a video encode gets suspended halfway.
> Virtual machines stop too, since they cannot run while the host computer sleeps.
>
> Wakamole asks the operating system to stay awake, the same way a video player does while a
> film is playing:
>
> - Windows: `SetThreadExecutionState`.
> - Linux: an inhibitor lock from logind (or elogind), over D-Bus.
> - macOS: an IOKit power assertion, the same thing `caffeinate` uses.
>
> The request lasts only as long as wakamole runs.
> When it exits, even by crashing, the request goes away and the normal sleep timeout is back.
>
> The alternative is changing the sleep timeout by hand, and every system keeps it somewhere else:
> Settings on Windows, System Settings or `pmset` on macOS, and on Linux wherever the desktop
> puts it.
> Then you have to remember to set it back afterwards.
> By default wakamole leaves the power settings alone, so there is nothing to set back.
> With `--hot` it also switches to the fastest power mode, the right way for each system,
> and switches back when it exits.
> A command run through wakamole gets Ctrl+C as usual, and its exit code is passed on,
> so wakamole fits in scripts.

## Menu

| Dish | What arrives at the table |
|------|---------------------------|
| `wakamole ffmpeg -i holiday.mkv holiday.mp4` | No naps until the video is done. |
| `wakamole ./script.sh` | No naps until the script is done. On Linux and macOS the shebang line picks the cook. |
| `wakamole script.ps1` | Windows only. No naps until the script is done. PowerShell does the cooking. |
| `wakamole script.bat` | Windows only. No naps until the batch file is done. Same for `.cmd`. Served from the current folder or the `PATH`. |
| `wakamole script.sh` | On Windows, Git Bash does the cooking, so bring Git for Windows. |
| `wakamole --wait 1234` | Your waiter tonight will be wakamole, waiting on process 1234. No naps until it has left the restaurant. |
| `wakamole --timeout 3600` | No naps for an hour. Also works with `--wait`, whichever comes first. |
| `wakamole` | No naps until somebody presses Ctrl+C. |

## Toppings

| Topping | What it does to your taco |
|---------|---------------------------|
| `--hot` | Switches to the best performance power mode, and back again when the plates are cleared. Not on macOS, sadly, Mac users have to make do with mild. |
| `--flameado` | Keeps the display on too. Named after queso flameado, cheese that is set on fire at the table so everybody has to look at it. |

The house special, served sizzling:

```sh
wakamole --hot --flameado python train_large_model.py
```

Not every kitchen has every topping:

| Topping | Windows | Linux | macOS |
|---------|---------|-------|-------|
| `--hot` | Best performance power mode | power-profiles-daemon, or the `performance` CPU governor as root | Not available |
| `--flameado` | Yes | Asks the desktop, through the portal, `org.freedesktop.ScreenSaver` or GNOME | Yes |

On Linux, `--hot` first asks power-profiles-daemon (or tuned-ppd) for the `performance` profile,
which is what the power menu of a desktop uses.
Without it, for example on a headless box, it sets the `performance` governor for all CPUs
instead, which needs root.
As root it also keeps the CPUs out of their deep sleep states through `/dev/cpu_dma_latency`,
since they are slow to wake up from, and that makes benchmarks wobbly.

`sudo` resets the `PATH`, so it finds neither wakamole nor your tools in `~/.cargo/bin`.
Pass the `PATH` along:

```sh
sudo env PATH="$PATH" wakamole --hot cargo bench
```

If a topping is not available, wakamole says so in one line and cooks without it.
The command runs either way.

## How to order

You need Rust and an appetite.

```sh
cargo install wakamole
```

This downloads the source from crates.io, builds it, and puts `wakamole` in `~/.cargo/bin`
(`%USERPROFILE%\.cargo\bin` on Windows), which the Rust installer has already added to the `PATH`.

## Dress code

- Windows: Windows 11. Add Git for Windows if you like your scripts with bash.
- Linux: systemd or elogind. Nothing to install, the D-Bus client is built in.
- macOS: nothing extra.

## Allergens

- Closing the lid or pressing the power button overrides wakamole, and the machine goes to sleep.
- On battery, Windows laptops with Modern Standby can nod off anyway, 5 minutes after the normal
  sleep timeout. Use mains power.
- On Windows, if you kill `wakamole --hot` from Task Manager, nobody turns off the stove.
  Set the power mode back yourself in Settings.
- On Linux, `sudo wakamole --hot make` only uses root for the stove.
  `make` runs as you, with your groups and your home folder.
- On Linux, killing `wakamole --hot` with `kill -9` leaves the CPU governors on `performance`.
  The next `--hot` run puts them back, and so does a reboot.
- On Linux over SSH, or anywhere outside a local desktop session, logind only hands out an idle
  lock, and says so.
  The machine does not nod off by itself, but a suspend that somebody asks for still goes ahead.
  As root, wakamole gets the full lock.
- On Linux without polkit, logind only takes requests from root.
- Two `--hot` runs at once share one stove, and the first one to leave turns it off.
- macOS has no `--hot`. Its power modes can only be switched with `pmset` as root, and High Power
  Mode only exists on some recent high-end Macs, mostly those with a Max chip.
  Wakamole still accepts `--hot`, so the same command works on every system, but on macOS it
  ignores it and says so.

## Joining the kitchen

Bug fixes and small changes can go straight to a pull request.
For a new dish, open an issue first and wait for a reply from the maintainer before you start chopping.
A larger pull request without that discussion is closed.
See the [contribution guidelines](https://github.com/HEnquist/wakamole/blob/master/CONTRIBUTING.md).

## Reviews

> "The demo is in four hours and the build takes three. I have had eleven coffees. The laptop has
> had none, and it is still awake. Thank you."
>
> ⭐⭐⭐⭐⭐ J. Doe, Senior Developer

> "I used to lie on the keyboard just for the attention. Now it stays warm all night, so I stay
> too. Best upgrade ever."
>
> ⭐⭐⭐⭐⭐ Whiskers, cat

> "My overnight builds finish now, which is great. But the keyboard stays warm all night, so
> Whiskers never gets off it. On Tuesday he pushed 'kkkkkkkkkkkkkkkkkkkk' to master."
>
> ⭐⭐⭐ A. Jones, Developer and cat owner

> "Tried it on our video conferencing app. Didn't work, I still fell asleep halfway through
> the synergy deep dive."
>
> ⭐ R. Smith, VP of Special Projects
