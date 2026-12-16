# License and third-party notices

MailDeck's original code and Signal example are available under the [MIT license](../LICENSE). The sample furniture creative is illustrative. Product names and marks belong to their respective owners. No affiliation with the mail providers is implied.

The optional temporary inbox uses [Mail.tm](https://mail.tm/). Its [API rules](https://docs.mail.tm/) require attribution and prohibit reselling and proxying the API. MailDeck accesses it directly from the desktop. The MIT license grants no rights to a hosted service.

The browser renderer uses a separately installed browser. Claude Code is an optional, separately installed MCP host. Neither client ships with the source.

Rust dependencies retain their own licenses. See [Cargo.lock](../Cargo.lock) for the pinned versions. Run the following command to inspect the dependency license declarations for Windows.

```powershell
(cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json).packages |
  Sort-Object name | Select-Object name, version, license
```

When redistributing compiled binaries, include the applicable dependency notices and license texts, including the fonts packaged by epaint_default_fonts. These include the Ubuntu Font Licence, SIL Open Font License and the notices for Hack and the emoji icon font. This repository distributes source and demo media.
