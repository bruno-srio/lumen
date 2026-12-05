# Security

Lumen only controls lights on the local network. It does not send telemetry, it does not have accounts, and it does not contact Yeelight or any other service.

## The protocol is not secure

Yeelight LAN Control, documented by Yeelight, sends discovery and commands as plain text. There is no authentication. Anyone who can reach a bulb on the network can:

- read its state
- turn it on or off and change its color
- pretend to be a bulb during discovery

Yeelight states that device security in this mode depends on the network. Keep lights on a network you trust. Do not forward TCP port 55443 or UDP port 1982 to the internet.

## What Lumen refuses to do

- It does not open a listening TCP port. Music mode, which would require one, is not implemented.
- It drops discovery replies whose address is not a private, link-local, or loopback IPv4 address.
- It drops a reply when the address in the message does not match the sender.
- It will not open a control connection to a public IP address.
- It will not open a control connection to a non-loopback address on any port other than TCP 55443. Loopback may use another port so the bundled simulator can run.
- It closes a control connection that sends a message longer than 8 KB.
- It remembers at most 64 lights. A saved list longer than that is trimmed when Lumen starts.
- It does not move a light that is currently connected when another announcement claims that light's id. A new address is used only after the current connection fails, which is how a light is found again after its address changes.
- When a light moves to a new address after a failed session, Lumen does not save that address or refresh the card from discovery until a control connection to the new endpoint completes an initial property read (`get_prop`) that returns usable power or brightness values. A later command result, a rename, or a property notification does not substitute for that read. If the read fails, Lumen closes the socket, marks the light unavailable, and can follow another advertisement without restarting.

These checks do not stop an attacker who is already on the LAN. They can still spoof both the source address and the message, and they can still claim a light whose connection is down before Lumen has verified the new endpoint.

## Flatpak

The Flatpak sandbox has no permission that means "local network only". Lumen requests `--share=network` because discovery uses UDP multicast and control uses TCP to addresses chosen by the bulbs. The same checks above still apply inside the sandbox. Lumen does not request access to the home directory, the session bus, or devices other than the GPU used by GTK.

## A known bulb bug

Some Yeelight firmware stops accepting LAN commands after the bulb has been powered for about 49.7 days, and answers every command with "client quota exceeded" until the bulb is power-cycled. Lumen reports this as "Not responding — try turning the light off and on at the switch" and stops retrying until you search again. It does not try to reboot the bulb through other protocols.
