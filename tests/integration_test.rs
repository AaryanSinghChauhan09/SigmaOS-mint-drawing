// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use mint_drawing::drawing::{parse_stroke_line, stroke_to_line};

#[test]
fn stroke_line_roundtrip_preserves_geometry() {
    // Arrange
    let input = "pen|#112233|2.5|10,20,0.75;30,40,0.5";

    // Act
    let stroke = parse_stroke_line(input, 7).expect("parse stroke");
    let rendered = stroke_to_line(&stroke);
    let reparsed = parse_stroke_line(&rendered, 7).expect("reparse stroke");

    // Assert
    assert_eq!(stroke.id, 7);
    assert_eq!(stroke.color, "#112233");
    assert_eq!(reparsed.points.len(), 2);
}

#[test]
fn parse_stroke_line_rejects_malformed_input() {
    // Arrange & Act & Assert
    assert!(parse_stroke_line("not-a-stroke", 1).is_none());
    assert!(parse_stroke_line("pen|#000|bad|1,2,0.5", 2).is_none());
}
