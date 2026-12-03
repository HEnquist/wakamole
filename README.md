# 🥑 wakamole

**Your laptop is tired. Your laptop does not get a vote.**

Wakamole keeps a Windows machine awake while something is running.
Like `caffeinate` on macOS, but you can dip a chip in it.

## Menu

| Dish | What arrives at the table |
|------|---------------------------|
| `wakamole cargo build --release` | No naps until the build is done. |
| `wakamole script.ps1` | No naps until the script is done. PowerShell does the cooking. |
| `wakamole --wait 1234` | Your waiter tonight will be wakamole, waiting on process 1234. No naps until it has left the restaurant. |
| `wakamole` | No naps until somebody presses Ctrl+C. Bottomless. |

## Toppings

| Topping | What it does to your taco |
|---------|---------------------------|
| `--hot` | Switches to the best performance power mode, and back again when the plates are cleared. Your lap may notice. |
| `--flameado` | Keeps the display on too. Named after queso flameado, cheese that is set on fire at the table so everybody has to look at it. |

The house special, served sizzling:

```sh
wakamole --hot --flameado cargo build --release
```

## How to order

You need Windows 11, Rust and an appetite.

```sh
cargo install wakamole
```

## Allergens

- May contain traces of mole.
- Contains no avocado. We are as disappointed as you are.
- Closing the lid or pressing the power button closes the kitchen, and the machine goes to sleep.
- On battery, laptops with Modern Standby can nod off anyway, 5 minutes after the normal sleep timeout. Feed them mains power.
- If you kill `wakamole --hot` from Task Manager, nobody turns off the stove. Set the power mode back yourself in Settings.

## Reviews

> "I have not slept since Thursday."
>
> ⭐⭐⭐⭐⭐ The laptop

> "Why is it so warm?"
>
> ⭐⭐ The lap
