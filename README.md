# Ruztpi Drawen

Papan tulis vektor mandiri untuk Ruztpi OS. Nama perintah dan paket adalah `rdrawen`. Sasaran awal adalah Raspberry Pi 1 dan Zero ARMv6 hard-float, Alpine Linux, X11, RAM 256–512 MB.

## Catatan rancangan awal

- Rust dengan x11rb dan rasterisasi CPU. Ikon alat digambar dari garis dan bidang. Keluaran X11 mendukung RGB565 dan TrueColor 24 bit.
- Papan dapat digeser dan diperbesar. Goresan, bentuk, teks dan gambar tetap dapat dipilih serta dipindahkan. Ruztpi Paint tetap terpisah untuk penyuntingan piksel.
- Input tekanan mengikuti sumbu Abs Pressure XInput 2. Mouse dan tablet yang hanya melaporkan koordinat menggunakan ketebalan tetap.
- Setiap versi yang lolos uji diterbitkan melalui GitHub Actions. Pengemasan APK terpisah di apkrepo setelah rilis.
- Referensi fungsi adalah [Drawy oleh KDE](https://apps.kde.org/drawy/). Kode dan ikon papan dibuat mandiri.
