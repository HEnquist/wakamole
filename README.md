# 🥑 wakamole

**No naps at work. This also applies to laptops.**

Your laptop is like a lazy cat.
It has found a warm spot, and the moment you look away it is curled up asleep on top of your
half-finished render.
Wakamole is the friend who keeps poking it.

Wakamole keeps a Windows machine awake while something is running.
Like `caffeinate` on macOS, but you can dip a nacho in it.

> **The serious bit.**
>
> Windows decides when to sleep by watching the keyboard and mouse.
> After a set time without any input, the machine goes to sleep, no matter how hard it is working.
> A long build, a big download or a video encode gets suspended halfway.
> Virtual machines stop too, since they cannot run while the host computer sleeps.
>
> Wakamole asks Windows to stay awake with `SetThreadExecutionState`,
> the same request a video player makes while a film is playing.
> The request lasts only as long as wakamole runs.
> When it exits, even by crashing, Windows drops the request and goes back to the normal sleep timeout.
>
> The power settings are left alone, so there is nothing to forget to set back afterwards.
> The one exception is `--hot`, which changes the power mode and restores it when wakamole exits.
> A command run through wakamole gets Ctrl+C as usual, and its exit code is passed on,
> so wakamole fits in scripts.

## Menu

| Dish | What arrives at the table |
|------|---------------------------|
| `wakamole ffmpeg -i holiday.mkv holiday.mp4` | No naps until the video is done. |
| `wakamole script.ps1` | No naps until the script is done. PowerShell does the cooking. |
| `wakamole script.bat` | No naps until the batch file is done. Same for `.cmd`. Served from the current folder or the `PATH`. |
| `wakamole script.sh` | No naps until the script is done. Git Bash does the cooking, so bring Git for Windows. |
| `wakamole --wait 1234` | Your waiter tonight will be wakamole, waiting on process 1234. No naps until it has left the restaurant. |
| `wakamole` | No naps until somebody presses Ctrl+C. |

## Toppings

| Topping | What it does to your taco |
|---------|---------------------------|
| `--hot` | Switches to the best performance power mode, and back again when the plates are cleared. |
| `--flameado` | Keeps the display on too. Named after queso flameado, cheese that is set on fire at the table so everybody has to look at it. |

The house special, served sizzling:

```sh
wakamole --hot --flameado python train_model.py --epochs 500
```

## How to order

You need Windows 11, Rust and an appetite.
Add Git for Windows if you like your scripts with bash.

```sh
cargo install wakamole
```

This downloads the source from crates.io, builds it, and puts `wakamole.exe` in
`%USERPROFILE%\.cargo\bin`, which the Rust installer has already added to the `PATH`.

## Allergens

- Closing the lid or pressing the power button overrides wakamole, and the machine goes to sleep.
- On battery, laptops with Modern Standby can nod off anyway, 5 minutes after the normal sleep
  timeout. Use mains power.
- If you kill `wakamole --hot` from Task Manager, nobody turns off the stove.
  Set the power mode back yourself in Settings.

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
