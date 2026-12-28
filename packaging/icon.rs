// Generate rdesk's native 16 x 16 little-endian ARGB icon and a fallback XPM.
use std::fs;
fn main() {
    let mut icon = vec![];
    let mut xpm = String::from("/* XPM */\nstatic const char *drawen[] = {\n\"16 16 5 1\",\n\"  c None\",\n\"# c #15366A\",\n\". c #FFFFFF\",\n\"+ c #2097D5\",\n\"* c #FFBE39\",\n");
    for y in 0i32..16 {
        let mut row = String::new();
        for x in 0i32..16 {
            let (k, c): (char, u32) =
                if (4..=14).contains(&x) && (1..=11).contains(&y) && (14..=16).contains(&(x + y)) {
                    if x == 4 || x == 14 {
                        ('#', 0xff15366a)
                    } else {
                        ('*', 0xffffbe39)
                    }
                } else if (1..=14).contains(&x) && (3..=13).contains(&y) {
                    if x == 1 || x == 14 || y == 3 || y == 13 {
                        ('#', 0xff15366a)
                    } else if y == 10 && x < 8
                        || x == 4 && y == 9
                        || y == 8 && x == 5
                        || y == 7 && x == 6
                    {
                        ('+', 0xff2097d5)
                    } else {
                        ('.', 0xffffffff)
                    }
                } else {
                    (' ', 0)
                };
            row.push(k);
            icon.extend_from_slice(&c.to_le_bytes());
        }
        xpm.push_str(&format!("\"{}\",\n", row));
    }
    xpm.push_str("};\n");
    fs::write("ruztpi-drawen.argb", icon).unwrap();
    fs::write("ruztpi-drawen.xpm", xpm).unwrap();
}
