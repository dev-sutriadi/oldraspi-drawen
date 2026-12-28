## Ganti alat dan warna lebih cepat

- Memilih alat, warna, ketebalan, dan transparansi hanya menggambar ulang bagian bilah yang berubah.
- Membuka dan menutup palet serta dialog tidak lagi menggambar ulang papan.

## Coba versi ARMv6

Unduh arsip dan SHA256SUMS di folder yang sama. Jalankan di terminal desktop dengan font-dejavu terpasang.

```sh
sha256sum -c SHA256SUMS
tar xzf rdrawen-armv6.tar.gz
cd rdrawen-armv6
./rdrawen stabilo.rdrawen
```

Papan siklus-air.rdrawen tetap tersedia tanpa sorotan. Uji ARM1176 menggunakan QEMU dan X11 virtual. Tekanan diuji dengan data simulasi. Raspberry Pi dan XP-Pen fisik belum diuji.
