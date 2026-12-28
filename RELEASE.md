## Stabilo untuk catatan dan gambar

Tekan **M** atau klik ikon stabilo di bawah pena. Pilih lima warna, transparansi 25%, 50% atau 75%, lebar 8–40 px dan ujung datar atau bulat. Tombol 1–5 mengatur lebar. Tekanan pena mengikuti sumbu XInput 2 jika tersedia.

Sorotan tetap rata ketika garis menyilang dalam satu sapuan. Gunakan V untuk memindahkan atau E untuk menghapus satu sorotan. Versi 0.2.0 tetap membuka papan lama. Untuk membuka papan yang memuat sorotan, gunakan versi 0.2.0 atau lebih baru.

## Coba versi ARMv6

Unduh arsip dan SHA256SUMS di folder yang sama. Jalankan di terminal desktop dengan font-dejavu terpasang.

```sh
sha256sum -c SHA256SUMS
tar xzf rdrawen-armv6.tar.gz
cd rdrawen-armv6
./rdrawen stabilo.rdrawen
```

Papan siklus-air.rdrawen tetap tersedia tanpa sorotan. Uji ARM1176 menggunakan QEMU dan X11 virtual. Tekanan diuji dengan data simulasi. Raspberry Pi dan XP-Pen fisik belum diuji.
