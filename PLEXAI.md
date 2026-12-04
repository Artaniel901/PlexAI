# PlexAI (dibangun di atas Mister Download Manager)

Created by Artaniel.

PlexAI versi ini adalah gabungan PlexAI dan Mister Download Manager (MDM) 0.5.2. Mesin unduhan,
jendela, dan seluruh fitur berasal dari MDM. Bagian PlexAI adalah nama, logo, tema bawaan
(charcoal, cyan, emerald), ekstensi Chrome dengan ID PlexAI yang lama, dan resolver MediaFire.

## Lisensi

MDM dirilis di bawah GNU GPL versi 3 atau yang lebih baru, sehingga PlexAI versi ini juga GPL-3.0.
Kalau PlexAI dibagikan ke orang lain, sertakan kode sumbernya (folder ini, atau zip `source`
di paket) dan pertahankan berkas `LICENSE` dan `ATTRIBUTION.md`. Kredit MDM:
Mister Download Manager, Copyright (C) 2026 Ahmed Nefzaoui,
https://github.com/anefzaoui/misterdownloadmanager.

## Yang diubah dari MDM

| Bagian | MDM | PlexAI |
| --- | --- | --- |
| Nama | Mister Download Manager | PlexAI (86 bahasa) |
| Program | `misterdownloadmanager*.exe` | `plexai.exe`, `plexai-cli.exe`, `plexai-nmhost.exe`, `plexai-mcp.exe` |
| Folder data | `%APPDATA%\misterdownloadmanager` | `%APPDATA%\PlexAI-Next` (terpisah dari PlexAI lama) |
| Host Chrome | `com.misterdownloadmanager.host` | `com.plexai.host` (PlexAI lama: `com.plexai.bridge`) |
| ID ekstensi | `oogbcl…` / Web Store | `bpcidgbgfagpeboeamaooenileefpjkl`, ID PlexAI yang lama |
| Tema bawaan | Classic | PlexAI (Classic dan tema lain tetap ada di View → Theme) |
| Ikon | logo MDM | emblem PlexAI |
| Pembaruan otomatis | rilis MDM di GitHub | mati, karena rilis MDM akan menimpa PlexAI. Versi baru dibuat dari sumber ini. |
| MediaFire | tidak ada | link `mediafire.com/file/...` diubah otomatis menjadi link unduhan langsung |
| Installer | AppId MDM | AppId PlexAI sendiri, jadi tidak menimpa MDM yang terpasang |

Alamat bantuan (Help) masih membuka halaman bantuan MDM, karena isinya berlaku sama.

## Build

```powershell
$env:Path = "D:\DevTools\rust\cargo\bin;$env:Path"
cargo build --release -p mdm-app -p mdm-nmhost -p mdm-cli -p mdm-mcp
```

## Gambar GitHub

`docs/images/social-preview-plexai.png` (1280x640) adalah pratinjau sosial repositori; unggah lewat Settings, Social preview. `docs/images/plexai-main.webp` dan `plexai-progress.webp` adalah tangkapan layar di README, diambil dari build ini dengan `tools/lab/docs-shots.ps1` (data demo, tanpa data pengguna; `cap-own.ps1` dijalankan sadar-DPI, karena PrintWindow dari proses yang tidak sadar-DPI menghasilkan gambar hitam di layar berskala 150%).
