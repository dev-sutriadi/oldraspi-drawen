## Kotak dan elips lebih lancar, penghapus bisa diseret

- Saat menarik garis, panah, kotak atau elips, layar hanya diperbarui di sepanjang garis tepinya.
- Tahan penghapus (atau tombol kanan) lalu seret untuk menghapus semua objek yang dilewati. Satu kali Urung mengembalikannya.

## Coba versi ARMv6

Unduh arsip dan SHA256SUMS di folder yang sama. Jalankan di terminal desktop dengan font-dejavu terpasang.

```sh
sha256sum -c SHA256SUMS
tar xzf rdrawen-armv6.tar.gz
cd rdrawen-armv6
./rdrawen stabilo.rdrawen
```

Papan siklus-air.rdrawen tetap tersedia tanpa sorotan. Uji ARM1176 menggunakan QEMU dan X11 virtual. Tekanan diuji dengan data simulasi. Raspberry Pi dan XP-Pen fisik belum diuji.
