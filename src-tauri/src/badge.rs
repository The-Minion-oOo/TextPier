const SIZE: usize = 32;
const SCALE: usize = 3;
const RED: [u8; 4] = [199, 30, 55, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b010, 0b010, 0b010],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];
const PLUS: [u8; 5] = [0, 0b010, 0b111, 0b010, 0];

pub fn badge_rgba(count: u32) -> (u32, u32, Vec<u8>) {
    let mut pixels = vec![0; SIZE * SIZE * 4];
    if count > 0 {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let dx = (2 * x + 1).abs_diff(SIZE);
                let dy = (2 * y + 1).abs_diff(SIZE);
                if dx * dx + dy * dy <= 30 * 30 {
                    paint(&mut pixels, x, y, RED);
                }
            }
        }

        let overflow = count > 9;
        let glyph_x = (SIZE - if overflow { 7 * SCALE } else { 3 * SCALE }) / 2;
        let glyph_y = (SIZE - 5 * SCALE) / 2;
        let digit = DIGITS[count.min(9) as usize];
        draw_glyph(&mut pixels, glyph_x, glyph_y, digit);
        if overflow {
            draw_glyph(&mut pixels, glyph_x + 4 * SCALE, glyph_y, PLUS);
        }
    }

    (SIZE as u32, SIZE as u32, pixels)
}

fn draw_glyph(pixels: &mut [u8], left: usize, top: usize, rows: [u8; 5]) {
    for (row, bits) in rows.into_iter().enumerate() {
        for column in 0..3 {
            if bits & (1 << (2 - column)) != 0 {
                for y in 0..SCALE {
                    for x in 0..SCALE {
                        paint(
                            pixels,
                            left + column * SCALE + x,
                            top + row * SCALE + y,
                            WHITE,
                        );
                    }
                }
            }
        }
    }
}

fn paint(pixels: &mut [u8], x: usize, y: usize, rgba: [u8; 4]) {
    let start = (y * SIZE + x) * 4;
    pixels[start..start + 4].copy_from_slice(&rgba);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_a_digit_on_a_circle_with_transparent_corners() {
        for count in [1, 9, 10, 999] {
            let (width, height, pixels) = badge_rgba(count);
            assert_eq!((width, height, pixels.len()), (32, 32, 32 * 32 * 4));
            for corner in [0, SIZE - 1, SIZE * (SIZE - 1), SIZE * SIZE - 1] {
                assert_eq!(&pixels[corner * 4..corner * 4 + 4], &[0; 4]);
            }
            let (texels, _) = pixels.as_chunks::<4>();
            assert!(texels.contains(&WHITE));
            assert!(texels.contains(&RED));
        }
    }

    #[test]
    fn clears_zero_and_uses_nine_plus_above_nine() {
        assert!(badge_rgba(0).2.iter().all(|channel| *channel == 0));
        assert_ne!(badge_rgba(1), badge_rgba(9));
        assert_ne!(badge_rgba(9), badge_rgba(10));
        assert_eq!(badge_rgba(10), badge_rgba(999));
    }
}
