# Password vault

The password vault is built in. It keeps logins, secure notes and cards on this PC. It has no account and no sync.

## Turn on the vault

1. Open **Vault** from the dashboard.
2. Choose a master password of at least 8 characters.
3. Confirm it.

The master password is never written to disk and no hash of it is kept. There is no recovery key.

## What the vault stores

An entry can be one of three types:

- **Login**: username, password, website, folder and notes.
- **Secure note**: a protected text note.
- **Card**: card details.

A login can also hold a **2FA secret**. The vault shows the current 6 to 8 digit code with the seconds left.

Entries can be:

- Put in folders.
- Marked as favourites.
- Searched by name, username, site, folder or note.

## Copy and generate

- **Copy user** puts the username on the Windows clipboard.
- **Copy password** puts the password on the clipboard.
- **Copy code** puts the current 2FA code on the clipboard.
- **Generate** makes a random 20-character password.

Other programs can read the Windows clipboard. Clear it when you are done.

## Import and export

The vault can read and write:

- Bitwarden JSON.
- Bitwarden CSV.
- PowerGuard's own encrypted export.

A plain Bitwarden export is not encrypted. Anyone who gets the file can read it. The page asks you to confirm before it writes one.

The encrypted PowerGuard export uses its own password. Keep that password safe.

The vault is not included in a settings backup. Export it from its own page if you need a copy.

## Check for leaks

The vault can check a password or an email address.

- **Check for leaks** sends only the first five characters of the password's SHA-1 hash to the free Pwned Passwords range service. The password never leaves the PC.
- **Check email** asks XposedOrNot, a free no-key breach service, which known breaches hold an address.

Both checks are off in offline mode. Nothing is saved.

These checks are separate from the vault encryption. A clean result does not mean the password is safe.

## Locking

The vault locks when:

- PowerGuard closes.
- The app lock locks.
- Five minutes pass without use.

**Lock now** locks it at once.

The app lock also blocks the browser extension from reading the vault.

## Browser extension

The browser extension has a **Vault** tab. It can:

- Unlock with the PowerGuard master password.
- List logins.
- Fill the visible username and password fields on the active page.
- Copy a value.
- Show a 2FA code with its countdown.

Only logins go to the browser. Secure notes and cards stay in PowerGuard. The extension keeps the entries in memory for five minutes. The helper never writes the vault.

An app lock stops the extension from reading the vault.

## Lost password

If the master password is forgotten, there is no reset. The only choice is **Delete the vault and all entries**, which loses them.

The same button turns the vault off. **Change master password** saves the entries again with a new salt and key.

## Privacy

The vault lives in:

```text
%APPDATA%\PowerGuard\data\vault.json
```

It holds a random 16-byte salt, the key cost, one encrypted block, and a flag and time. The key is PBKDF2-HMAC-SHA256 with 600,000 rounds. The data is ChaCha20-Poly1305 with a 256-bit key.

The vault is local. It is not exported with settings and is never included in a bug report.

## Related

- [Security and privacy](security-and-privacy.md)
- [Browser extension](browser-extension.md)
- [Data and logs](data-and-logs.md)
- [README.md](../README.md#password-vault)
