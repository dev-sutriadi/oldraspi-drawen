## Ember, palet warna dan CPU lebih ringan

- Alat **Ember** (B) mengisi area sewarna di bagian kanvas yang terlihat.
- **Palet warna** (C atau kotak warna di kiri bawah), termasuk Warna lain untuk warna bebas.
- Dialog Buka, Simpan dan Simpan perubahan kini sama dengan aplikasi Ruztpi lain.
- CPU jauh lebih ringan saat mencoret dekat tepi kanvas, menarik bentuk dan memindahkan objek. Menggeser papan belum berubah.

Berkas yang berisi isian ember hanya bisa dibuka dengan 0.3.0 atau lebih baru.

## Coba versi ARMv6

Unduh arsip dan SHA256SUMS di folder yang sama. Jalankan di terminal desktop dengan font-dejavu terpasang.

```sh
sha256sum -c SHA256SUMS
tar xzf rdrawen-armv6.tar.gz
cd rdrawen-armv6
./rdrawen stabilo.rdrawen
```

Papan siklus-air.rdrawen tetap tersedia tanpa sorotan. Uji ARM1176 menggunakan QEMU dan X11 virtual. Tekanan diuji dengan data simulasi. Raspberry Pi dan XP-Pen fisik belum diuji.
