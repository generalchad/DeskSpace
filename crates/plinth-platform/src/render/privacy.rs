//! Privacy mode's look as plain math (ROADMAP D34): where a masked name's
//! bars go, one per word, and an icon pixelated for a target that cannot
//! blur it. `d2d/privacy.rs` draws both.

/// One redacted letter's bar width, as a share of the font size: about the
/// average advance of a Segoe UI letter, so a bar is about as wide as the
/// word it hides.
pub(crate) const LETTER_SHARE: f32 = 0.5;
/// The gap between two words' bars, as a share of the font size: Segoe UI's
/// space advance.
pub(crate) const SPACE_SHARE: f32 = 0.27;
/// How many blocks a pixelated icon is cut into along its longer side:
/// enough to keep its colors, too few to keep its shape.
pub(crate) const PIXELATE_BLOCKS: u32 = 5;

/// Where a box puts each line, as its text format says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Leading,
    Center,
    Trailing,
}

/// The box a masked text's bars are laid out in, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BarBox {
    pub width: f32,
    /// One letter's bar width; see `LETTER_SHARE`.
    pub letter: f32,
    /// The gap between two words; see `SPACE_SHARE`.
    pub space: f32,
    pub align: Align,
    /// The most lines the box holds.
    pub lines: u32,
}

/// One word's bar: on line `line` (from 0), from `left` and `width` wide, in
/// pixels from the box's left edge, never past its right edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bar {
    pub line: u32,
    pub left: f32,
    pub width: f32,
}

/// A line of the box: the letters from `start` up to `end`, `width` wide,
/// and where the next line starts looking.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    start: usize,
    end: usize,
    width: f32,
}

impl BarBox {
    fn words_width(&self, letters: usize) -> f32 {
        letters as f32 * self.letter
    }

    /// The line from `from`: as many words as fit, as DirectWrite wraps
    /// them. A word wider than the box on its own is broken where the box
    /// ends, and keeps at least one letter, so every line moves on.
    fn line(&self, text: &[u16], from: usize) -> Option<Line> {
        let start = skip_gaps(text, from);
        if start >= text.len() || self.letter <= 0.0 {
            return None;
        }
        let mut line = Line {
            start,
            end: start,
            width: 0.0,
        };
        let mut at = start;
        loop {
            let word = skip_gaps(text, at);
            if word >= text.len() {
                return Some(line);
            }
            let word_end = word_end(text, word);
            let gap = if line.end > start { self.space } else { 0.0 };
            let width = line.width + gap + self.words_width(word_end - word);
            if width <= self.width {
                line.end = word_end;
                line.width = width;
                at = word_end;
                continue;
            }
            if line.end == start {
                let fits = (self.width / self.letter).floor() as usize;
                line.end = word + fits.clamp(1, word_end - word);
                line.width = self.words_width(line.end - word);
            }
            return Some(line);
        }
    }

    /// Where a line `width` wide starts, by the box's alignment.
    fn indent(&self, width: f32) -> f32 {
        let room = (self.width - width).max(0.0);
        match self.align {
            Align::Leading => 0.0,
            Align::Center => room / 2.0,
            Align::Trailing => room,
        }
    }
}

/// Whether a UTF-16 unit is whitespace: a gap between words. A redacted
/// text keeps its whitespace and replaces everything else.
fn is_gap(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace)
}

fn skip_gaps(text: &[u16], from: usize) -> usize {
    from + text[from.min(text.len())..]
        .iter()
        .take_while(|unit| is_gap(**unit))
        .count()
}

fn word_end(text: &[u16], from: usize) -> usize {
    from + text[from.min(text.len())..]
        .iter()
        .take_while(|unit| !is_gap(**unit))
        .count()
}

/// How many lines `text`'s bars take in `layout`, at most its `lines`.
pub(crate) fn line_count(text: &[u16], layout: BarBox) -> u32 {
    let mut count = 0;
    let mut from = 0;
    while count < layout.lines {
        let Some(line) = layout.line(text, from) else {
            break;
        };
        from = line.end;
        count += 1;
    }
    count
}

/// `text`'s bars in `layout`, line by line and word by word. Nothing is
/// allocated, so a painter can walk them while it draws.
pub(crate) fn bars(text: &[u16], layout: BarBox) -> Bars<'_> {
    Bars {
        text,
        layout,
        line: None,
        lines: 0,
        from: 0,
    }
}

/// The iterator `bars` returns.
pub(crate) struct Bars<'a> {
    text: &'a [u16],
    layout: BarBox,
    /// The line being walked, its number, where its next word is looked
    /// for, and where the last bar ended.
    line: Option<(Line, u32, usize, f32)>,
    /// How many lines have been started.
    lines: u32,
    /// Where the next line starts looking.
    from: usize,
}

impl Iterator for Bars<'_> {
    type Item = Bar;

    fn next(&mut self) -> Option<Bar> {
        loop {
            if let Some((line, number, at, right)) = &mut self.line {
                let word = skip_gaps(self.text, *at);
                if word < line.end {
                    let end = word_end(self.text, word).min(line.end);
                    let gap = if word > line.start {
                        self.layout.space
                    } else {
                        0.0
                    };
                    let left = *right + gap;
                    let width = self.layout.words_width(end - word);
                    *at = end;
                    *right = left + width;
                    let width = width.min(self.layout.width - left);
                    if width > 0.0 {
                        return Some(Bar {
                            line: *number,
                            left,
                            width,
                        });
                    }
                    continue;
                }
                self.line = None;
            }
            if self.lines >= self.layout.lines {
                return None;
            }
            let line = self.layout.line(self.text, self.from)?;
            self.from = line.end;
            let indent = self.layout.indent(line.width);
            self.line = Some((line, self.lines, line.start, indent));
            self.lines += 1;
        }
    }
}

/// `pixels`, `width` by `height` premultiplied BGRA rows from the top, cut
/// into square blocks, `blocks` along the longer side, each filled with the
/// average of its pixels. Averaging premultiplied values keeps every color
/// within its alpha, so the result is valid premultiplied BGRA too. The
/// result is as large as the input, so it draws in the icon's place.
pub(crate) fn pixelate(pixels: &[u8], width: u32, height: u32, blocks: u32) -> Vec<u8> {
    let (width, height) = (width as usize, height as usize);
    debug_assert_eq!(pixels.len(), width * height * 4);
    let side = width.max(height).div_ceil(blocks.max(1) as usize).max(1);
    let mut out = vec![0; pixels.len()];
    for top in (0..height).step_by(side) {
        let rows = top..(top + side).min(height);
        for left in (0..width).step_by(side) {
            let columns = left..(left + side).min(width);
            let at = |row: usize, column: usize| (row * width + column) * 4;
            let mut sum = [0u32; 4];
            for row in rows.clone() {
                for column in columns.clone() {
                    let pixel = &pixels[at(row, column)..][..4];
                    for (total, channel) in sum.iter_mut().zip(pixel) {
                        *total += u32::from(*channel);
                    }
                }
            }
            let count = (rows.len() * columns.len()) as u32;
            let average = sum.map(|total| ((total + count / 2) / count) as u8);
            for row in rows.clone() {
                for column in columns.clone() {
                    out[at(row, column)..][..4].copy_from_slice(&average);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    /// A box whose letters are 5 px and gaps 3 px, so widths are easy sums.
    fn layout(width: f32, align: Align, lines: u32) -> BarBox {
        BarBox {
            width,
            letter: 5.0,
            space: 3.0,
            align,
            lines,
        }
    }

    fn all(name: &str, layout: BarBox) -> Vec<Bar> {
        bars(&text(name), layout).collect()
    }

    fn bar(line: u32, left: f32, width: f32) -> Bar {
        Bar { line, left, width }
    }

    #[test]
    fn each_word_gets_a_bar_as_wide_as_its_letters() {
        assert_eq!(
            all("███ ██████", layout(100.0, Align::Leading, 1)),
            [bar(0, 0.0, 15.0), bar(0, 18.0, 30.0)]
        );
        // A run of gaps is one gap, and gaps at either end take no room.
        assert_eq!(
            all("  ██   ██ ", layout(100.0, Align::Leading, 1)),
            [bar(0, 0.0, 10.0), bar(0, 13.0, 10.0)]
        );
        assert!(all("", layout(100.0, Align::Leading, 1)).is_empty());
        assert!(all("   ", layout(100.0, Align::Leading, 2)).is_empty());
    }

    #[test]
    fn a_line_sits_where_the_format_aligns_it() {
        // Two words of 15 and 10 px with a 3 px gap: 28 px of a 100 px box.
        let line = |align| all("███ ██", layout(100.0, align, 1));
        assert_eq!(
            line(Align::Center),
            [bar(0, 36.0, 15.0), bar(0, 54.0, 10.0)]
        );
        assert_eq!(
            line(Align::Trailing),
            [bar(0, 72.0, 15.0), bar(0, 90.0, 10.0)]
        );
    }

    #[test]
    fn words_wrap_to_the_lines_the_box_holds() {
        // 15 + 3 + 15 = 33 px fits a 35 px box; the third word wraps.
        let two = layout(35.0, Align::Leading, 2);
        let name = "███ ███ ███";
        assert_eq!(
            all(name, two),
            [bar(0, 0.0, 15.0), bar(0, 18.0, 15.0), bar(1, 0.0, 15.0)]
        );
        assert_eq!(line_count(&text(name), two), 2);
        // With one line, what does not fit is not drawn.
        let one = layout(35.0, Align::Leading, 1);
        assert_eq!(all(name, one), [bar(0, 0.0, 15.0), bar(0, 18.0, 15.0)]);
        assert_eq!(line_count(&text(name), one), 1);
        // A wrapped line is aligned on its own width.
        let centered = layout(35.0, Align::Center, 2);
        assert_eq!(all(name, centered)[2], bar(1, 10.0, 15.0));
    }

    #[test]
    fn a_word_wider_than_the_box_breaks_where_the_box_ends() {
        // Twelve letters in a 32 px box: six fit (30 px), then the rest.
        let name = "████████████";
        assert_eq!(
            all(name, layout(32.0, Align::Leading, 2)),
            [bar(0, 0.0, 30.0), bar(1, 0.0, 30.0)]
        );
        // A box narrower than a letter still shows one, cut at its edge.
        assert_eq!(all("██", layout(3.0, Align::Center, 1)), [bar(0, 0.0, 3.0)]);
    }

    #[test]
    fn no_bar_runs_past_the_box_and_a_box_without_room_has_none() {
        let narrow = layout(12.0, Align::Leading, 1);
        for bar in all("█ ████ ██", narrow) {
            assert!(bar.left + bar.width <= 12.0, "{bar:?}");
        }
        assert!(all("██", layout(10.0, Align::Leading, 0)).is_empty());
        let no_letters = BarBox {
            letter: 0.0,
            ..layout(10.0, Align::Leading, 1)
        };
        assert!(all("██", no_letters).is_empty());
    }

    #[test]
    fn pixelating_fills_each_block_with_its_average() {
        // A 4 x 2 icon in two blocks across: an opaque red half and a
        // half-transparent white half, each with one stray pixel.
        let red = [0, 0, 200, 255];
        let white = [128, 128, 128, 128];
        let black = [0, 0, 0, 255];
        let clear = [0, 0, 0, 0];
        #[rustfmt::skip]
        let pixels: Vec<u8> = [
            red, red, white, white,
            red, black, white, clear,
        ]
        .concat();
        let out = pixelate(&pixels, 4, 2, 2);
        assert_eq!(out.len(), pixels.len());
        let left = [0, 0, 150, 255];
        let right = [96, 96, 96, 96];
        #[rustfmt::skip]
        let expected: Vec<u8> = [
            left, left, right, right,
            left, left, right, right,
        ]
        .concat();
        assert_eq!(out, expected);
    }

    #[test]
    fn pixelating_keeps_premultiplied_colors_within_their_alpha() {
        let pixels: Vec<u8> = (0..32 * 32u32)
            .flat_map(|index| {
                let alpha = (index * 7 % 256) as u8;
                [alpha / 2, alpha / 3, alpha, alpha]
            })
            .collect();
        let out = pixelate(&pixels, 32, 32, PIXELATE_BLOCKS);
        for pixel in out.as_chunks::<4>().0 {
            assert!(
                pixel[..3].iter().all(|channel| *channel <= pixel[3]),
                "{pixel:?}"
            );
        }
        // A thumbnail's longer side sets the block size; a 1 px icon stays.
        assert_eq!(pixelate(&[1, 2, 3, 4], 1, 1, PIXELATE_BLOCKS), [1, 2, 3, 4]);
        assert_eq!(pixelate(&[0; 40 * 10 * 4], 40, 10, 5).len(), 40 * 10 * 4);
    }
}
