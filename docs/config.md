# apprecch.json: set everything up from one file

Instead of filling in each store by hand, describe your apps and store accounts in one file and import it. An AI assistant can write this file for you.

```bash
apprecch config template -o apprecch.json   # template with every store and field
apprecch config check apprecch.json         # validate; saves nothing, never prints secrets
apprecch config import apprecch.json        # apps → local app list, accounts → local secrets file
```

In the desktop app: **Stores & credentials → Import config file**.

## Format

```json
{
  "$schema": "https://raw.githubusercontent.com/happydigua/AppRecch/main/docs/apprecch.schema.json",
  "apps": [
    {
      "name": "PennyBook",
      "android_package": "com.example.penny",
      "harmony_bundle": "com.example.penny",
      "ios_bundle_id": "com.example.penny",
      "macos_bundle_id": "com.example.penny.mac",
      "stores": ["huawei_harmony", "huawei_android", "oppo", "vivo", "tencent", "app_store", "mac_app_store", "google_play"],
      "store_ids": { "tencent": "1101234567" }
    }
  ],
  "accounts": {
    "oppo": {
      "client_id": "1234567",
      "client_secret": { "env": "OPPO_CLIENT_SECRET" }
    },
    "xiaomi": {
      "email": "dev@example.com",
      "private_key": { "file": "~/keys/xiaomi-private-key.txt" },
      "cert_file": "~/keys/xiaomi.cer"
    },
    "apple": {
      "issuer_id": "69a6de7e-0000-47e3-e053-5b8c7c11a4d1",
      "key_id": "2X9R4HXF34",
      "key_file": "~/keys/AuthKey_2X9R4HXF34.p8"
    },
    "google_play": {
      "key_file": "~/keys/play-service-account.json"
    }
  }
}
```

The `$schema` line lets editors (VS Code, Cursor, JetBrains…) and AI tools validate the file and autocomplete store ids and fields; every field is described in [apprecch.schema.json](apprecch.schema.json). Run `apprecch config template` for the current list of store ids, accounts and fields. A TOML file with the same shape is accepted too.

### Secret values

Each secret field accepts:

| Written as | Meaning |
| --- | --- |
| `{ "env": "VAR" }` | read from an environment variable when importing |
| `{ "file": "~/path" }` | read from a file (trimmed) when importing |
| `"plain value"` | works, but the file now contains a secret: delete it after importing |

Use `env` or `file` references when an AI tool helps you write the file: it can organise everything without ever seeing a key. Relative paths resolve from the config file's folder on the command line, and from your home folder in the desktop app.

### Several clients

If you publish for several companies, each one is a *client* in AppRecch with
its own apps, store accounts, signing files and backup destinations. Top-level
`apps` and `accounts` go to the client chosen in AppRecch (or `--client`).
To set up several clients from one file, list them under `clients`; a client
that doesn't exist yet is created on import:

```json
{
  "clients": [
    {"name": "Acme Ltd", "apps": [ … ], "accounts": {"oppo": { … }}},
    {"name": "Beta Studio", "apps": [ … ], "accounts": { … }}
  ]
}
```

On the command line, `apprecch clients` lists clients, `apprecch clients add
"Acme Ltd"` adds one, `apprecch clients use "Acme Ltd"` switches, and every command
takes `--client <name or id>`. Environment variables can be scoped to a client:
Use the actual client ID from `apprecch clients --json`, uppercased with hyphens replaced by underscores. `APPRECCH_<CLIENT>_<SET>_<FIELD>` is scoped to that client. Only the default client also reads `APPRECCH_<SET>_<FIELD>`. Environment overrides are excluded from backups. An explicit `{"env": "..."}` reference in an imported file resolves and saves the value as part of the import.

A client can hold more than one account at the same store (add it on the
Store accounts page with ＋); each app picks which account it uses.

### What importing does

- Accounts are saved to AppRecch's local secrets file (`secrets.json` in the data folder, unencrypted until local vault encryption is enabled), one entry per account. Existing accounts with the same name are replaced.
- Use `macos_bundle_id` for a separate macOS app. Leaving it out falls back to `ios_bundle_id`. A Mac App Store upload uses a signed `.pkg`.
- Apps are added to the local app list. An app with the same name or Android package is updated instead of duplicated.
- `store_ids` holds the app's own id at stores that can't find it by package name alone: `tencent` (应用宝 app ID), `amazon` (Amazon App ID) and `microsoft` (Store ID). Ids already saved in the app are kept when the file leaves them out.
- If anything has an error, nothing is saved.
- Import resolves references locally and saves the selected entries. Online verification contacts the relevant provider. Keep the source file outside version control. See [privacy and recovery](privacy.md).

### Preview a release

The following flags apply to v0.1.18. Run `apprecch --json stores` and inspect `publishing` for accepted package kinds, submission, scheduling and listing capabilities. To read the encrypted local vault, start the command with `apprecch --unlock` in an interactive terminal. Never put a passphrase on the command line.

- `--google-track production` is the default for Google Play. The other supported values are `qa` (internal), `alpha` and `beta`. Preview and execution use the same track. See [Google Play tracks](https://developers.google.com/android-publisher/tracks).
- `--notes-locale ja-JP` selects the release notes locale where supported. On the desktop, the listing and media target can be chosen independently. Apple language codes follow the [App metadata specification](https://help.apple.com/asc/appsspec/en.lproj/static.html). Create a missing localization in the store before editing it.
- `--at 2028-11-05T01:30-04:00` and `--at 2028-11-05T05:30Z` identify the same instant. Use minute precision. A time without a zone uses UTC+08:00 for compatibility. The desktop requires an explicit choice when a local time occurs twice. Schedule only supported stores.
- `apprecch metadata update --store honor --description-file new.txt --screenshots` changes the listing of a live app and submits it for review without a new version. Without `--confirm CODE` it only previews. It works for Huawei (HarmonyOS, Android, AppGallery global), Honor, Xiaomi, OPPO, Meizu, Google Play, Samsung, Amazon and Microsoft; the last two take text only. It stops when something is in review or an unpublished new version is in the way.
- An ordinary status lookup does not open a Play edit. A listing read can create a temporary edit, which can conflict with other work on that account. The desktop requests consent. If cleanup cannot be confirmed, check Play Console before proceeding. See [editing workflow](https://developers.google.com/android-publisher/edits) and [deleting an edit](https://developers.google.com/android-publisher/api-ref/rest/v3/edits/delete).

Omit `--confirm` to preview. If the store, package, account, release content or schedule changes, preview again. After an interrupted write, check the provider console and the local release receipt before deciding whether to send another request.

## For AI coding tools

The MCP server has two read-only tools for this: `get_config_template` returns the template, and `check_config` validates a file on disk and reports problems by location (`accounts.oppo.client_secret`) without returning values. Write secrets as `env` / `file` references, never ask the user to paste keys into the chat, and let the user run the import.
