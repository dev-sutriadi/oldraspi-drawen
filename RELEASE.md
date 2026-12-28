Papan tulis Rust untuk X11 dengan pena bertekanan, garis, panah, kotak, elips, teks, gambar PNG, serta urung dan ulang. Simpan papan sebagai .rdrawen atau ekspor tampilan ke PNG.

Unduh arsip dan SHA256SUMS di folder yang sama. Jalankan dari terminal desktop Ruztpi OS.

```sh
sha256sum -c SHA256SUMS
tar xzf rdrawen-armv6.tar.gz
cd rdrawen-armv6
./rdrawen siklus-air.rdrawen
```

Perlu font-dejavu. Tombol F1 membuka bantuan. Untuk memeriksa tekanan, pilih pena dan ketebalan terbesar lalu variasikan tekanan saat menarik garis. Sensor perlu tersedia di XInput 2. Pengujian emulator ARM1176 belum mencakup tablet fisik atau Raspberry Pi fisik.
