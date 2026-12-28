# Ruztpi Drawen

Papan tulis vektor mandiri untuk Raspberry Pi 1 dan Zero ARMv6 dengan Ruztpi OS, Alpine armhf dan X11. Digunakan untuk sketsa, penjelasan di kelas, diagram dan catatan. Ruztpi Paint tetap tersedia terpisah untuk penyuntingan piksel.

![Stabilo pada papan Siklus Air](https://github.com/dev-sutriadi/oldraspi-drawen/releases/download/v0.2.0/stabilo.png)

## Pasang di Ruztpi OS

Paket opsional untuk Alpine 3.25 armhf tersedia di [apkrepo](https://apkrepo.sutriadi.com/).

```sh
sudo apk update
sudo apk add rdrawen
rdrawen
```

Untuk memperbarui versi lama, jalankan `sudo apk update && sudo apk upgrade rdrawen`.

Untuk menyunting contoh, buat salinan di folder pribadi. Berkas asli yang dipasang APK hanya dapat dibaca pengguna biasa.

```sh
cp -i /usr/share/rdrawen/stabilo.rdrawen "$HOME/stabilo.rdrawen"
rdrawen "$HOME/stabilo.rdrawen"
```

## Mencoba tanpa instalasi

Unduh arsip dan SHA256SUMS dari [Releases](https://github.com/dev-sutriadi/oldraspi-drawen/releases). Dari terminal desktop, jalankan perintah berikut di folder unduhan.

```sh
sha256sum -c SHA256SUMS
tar xzf rdrawen-armv6.tar.gz
cd rdrawen-armv6
./rdrawen
```

Jalankan `./rdrawen stabilo.rdrawen` untuk membuka papan contoh yang dapat disunting. Gunakan Ctrl+Shift+S untuk membuat salinan. Font DejaVu Sans harus terpasang (`sudo apk add font-dejavu`). Perintah `rdrawen` berlaku setelah program dipasang ke PATH.

## Stabilo

Tekan **M** atau klik ikon stabilo di bawah pena. Pilihan awal adalah kuning, lebar 24 px, transparansi 50% dan ujung datar. Pada bilah bawah, pilih kuning, hijau, merah muda, biru atau oranye. Angka 1–5 memilih lebar 8, 16, 24, 32 atau 40 px pada zoom 100%. Ujung datar cocok untuk baris teks. Ujung bulat cocok untuk sorotan bebas. Di jendela sempit, kedua pilihan ditandai persegi dan lingkaran.

Transparansi 25% memberi warna paling kuat, 50% sedang dan 75% paling ringan. Sapuan yang berbalik arah tetap merata hingga pena diangkat. Untuk mempertegas warna, buat sapuan baru. Pengaturan warna dan ukuran pena tetap tersimpan saat berpindah alat.

Setiap sorotan bisa dipindahkan dengan V atau dihapus dengan E tanpa merusak isi di bawahnya. Papan versi 0.1.0 tetap bisa dibuka. Simpan salinan jika masih memakai versi lama karena berkas yang berisi sorotan memerlukan Drawen 0.2.0 atau lebih baru. Gunakan Ctrl+E untuk berbagi tampilan PNG.

## Menggambar

| Tombol | Fungsi |
|---|---|
| M, 1 sampai 5 | Stabilo dan ketebalan. Pilih transparansi serta bentuk ujung di bilah bawah. |
| P, 1 sampai 5 | Pena dan ketebalan. Klik palet untuk memilih warna. |
| V, Delete | Pilih objek, seret untuk memindahkan, hapus dengan Delete. Klik garis tepi untuk memilih bentuk. |
| E atau klik kanan | Hapus satu objek utuh. Tahan dan seret untuk menghapus semua yang dilewati; satu kali Ctrl+Z mengembalikannya. |
| B | Ember. Klik untuk mengisi area sewarna di bagian kanvas yang terlihat. |
| C atau kotak warna di kiri bawah | Palet warna, dengan Warna lain untuk warna bebas. |
| Klik ganda kotak warna | Ubah isi kotak di bilah bawah, untuk pena maupun stabilo. Pilihan disimpan di `~/.config/rdrawen/palet.json`. |
| L, A, R, O | Garis, panah, kotak, elips. |
| T | Klik posisi, ketik satu baris lalu Enter. Ukuran teks mengikuti pilihan ketebalan. |
| H atau seret tombol tengah | Geser papan ke segala arah. |
| Roda mouse, +, -, 0 | Zoom 12,5–600 persen atau kembali ke 100 persen. |
| G, F1, Esc | Kisi titik, bantuan, batal. |
| Ctrl+Z, Ctrl+Y | Urung dan ulang. |
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S | Baru, buka, simpan, simpan sebagai. |
| Ctrl+I, Ctrl+E | Sisipkan PNG atau ekspor bagian yang terlihat tanpa kisi dan alat. |

Dialog Buka, Simpan, Simpan perubahan dan palet warna sama dengan aplikasi Ruztpi lain (`ruztpi-dialog` dari [oldraspi-common](https://github.com/dev-sutriadi/oldraspi-common)). Ekstensi ditambahkan bila belum ada. Berkas .rdrawen adalah JSON versi 1 yang menyertakan data PNG, posisi papan, skala dan tekanan titik. Versi awal belum menyediakan teks kaya, beberapa halaman atau perubahan ukuran objek.

## Drawing pad

Hubungkan tablet ke desktop X11. Program mencari sumbu **Abs Pressure** pada perangkat XInput 2 saat dibuka dan saat daftar perangkat berubah. Indikator sensor berarti sumbu tersebut terdeteksi. Untuk menguji, pilih P atau M lalu 5 dan buat garis dengan tekanan perlahan meningkat. Gunakan V untuk menggeser goresan sebagai satu objek. Bila hanya posisi dan klik yang tersedia, pena bekerja dengan ketebalan tetap. Program tidak memasang driver. Dukungan XP-Pen bergantung pada model, kernel dan driver X11.

Untuk diagnosis gunakan `xinput list` lalu `xinput list --long ID` jika alat xinput tersedia. Bandingkan dengan mode mouse `RDRAWEN_CORE=1 ./rdrawen`. Jangan menjalankan aplikasi sebagai root.

## Desain dan pengujian

Rust 1.88, x11rb, tiny-skia, ab_glyph dan ruztpi-dialog. Semuanya terkompilasi ke dalam biner. Ikon alat digambar langsung. Buffer RGBA mengikuti ukuran jendela, sekitar 2,42 MiB pada 1004 × 632, dan dikirim dalam format X11 RGB565 atau TrueColor 24 bit. Angka ini hanya untuk satu buffer. Pembaruan goresan di tengah kanvas mengirim area yang berubah. Batas awal per papan berupa 3.000 objek, 180.000 titik, 3 megapiksel gabungan untuk gambar, dan berkas maksimal 16 MB. Riwayat berbagi objek tetap dengan batas 40 tahap serta estimasi biaya penyimpanan. Sasaran RAM perangkat 256–512 MB masih perlu pengujian pada perangkat fisik.

```sh
rustup target add arm-unknown-linux-musleabihf
cargo test --locked
sh scripts/package.sh
qemu-arm -cpu arm1176 dist/rdrawen-armv6/rdrawen --preview examples/stabilo.rdrawen contoh.png
```

Stabilo menggunakan satu bit per piksel untuk menandai area yang sudah diwarnai dalam satu sapuan, sekitar 77,5 KiB pada 1004 × 632. Tidak ada dependensi tambahan.

Isian ember disimpan sebagai deretan garis mendatar pada skala saat diisi. Berkas yang berisi isian memerlukan Drawen 0.3.0 atau lebih baru. Saat menggambar di layar, pembaruan dibatasi sekitar 40 kali per detik, sedangkan semua sampel pena tetap dicatat.

Tes mencakup ember, dialog bersama, palet, goresan di tepi, penyeretan, ujung stabilo, transparansi, tampilan kecil, data tekanan sintetis, pembaruan parsial, zoom, bentuk, riwayat, pembatalan, konversi warna, dokumen rusak dan PNG. Uji lokal ARM1176 QEMU dengan X11 virtual 16 dan 24 bit mencakup input mouse, teks, kotak, stabilo, simpan dan ekspor. Raspberry Pi fisik serta XP-Pen fisik belum diuji.

## Rilis

Workflow menguji dan membangun biner musl ARMv6 dari main, lalu membuat tag dan GitHub Release baru dari versi Cargo. Arsip memuat biner, contoh, dokumentasi, entri desktop serta ikon ARGB dan XPM. Pengemasan APK dan penandatanganan dikelola terpisah di [apkrepo](https://github.com/dev-sutriadi/apkrepo) setelah rilis.

## Kredit

Referensi fungsi [Drawy dari KDE](https://apps.kde.org/drawy/) dan [repositori Drawy](https://invent.kde.org/graphics/drawy). Implementasi Rust, contoh dan ikon dibuat untuk Drawen. Pendekatan X11 mengacu pada [Ruztpi Paint](https://github.com/dev-sutriadi/oldraspi-paint). Tidak ada aset atau kode sumber Drawy yang disalin.
