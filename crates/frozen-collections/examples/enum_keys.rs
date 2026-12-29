//! Using the Scalar derive macro with enums and wrapper structs for efficient lookup.
//!
//! The `Scalar` derive macro lets you use enum variants, and structs
//! which wrap a single scalar, as keys in `FzScalarMap`, `FzScalarSet`,
//! `fz_scalar_map!` and `fz_scalar_set!`, which can produce very
//! fast lookups (dense or sparse array indexing instead of hashing).

#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::wildcard_imports,
    clippy::needless_pass_by_value,
    reason = "Examples prioritize readability"
)]

use frozen_collections::*;

#[derive(Scalar, Eq, PartialEq, Ord, PartialOrd, Clone, Copy, Debug)]
enum Color {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Indigo,
    Violet,
}

#[derive(Scalar, Eq, PartialEq, Ord, PartialOrd, Clone, Copy, Debug)]
enum Direction {
    North,
    South,
    East,
    West,
}

/// An enum with explicit discriminants.
#[derive(Scalar, Eq, PartialEq, Ord, PartialOrd, Clone, Copy, Debug)]
enum Status {
    Ok = 200,
    NotFound = 404,
    InternalError = 500,
}

/// A struct which keeps user ids apart from other numbers.
#[derive(Scalar, Eq, PartialEq, Ord, PartialOrd, Clone, Copy, Debug)]
struct UserId(u32);

fn main() {
    // Enum keys produce dense array lookups — extremely fast.
    let color_hex = fz_scalar_map!({
        Color::Red: "#FF0000",
        Color::Orange: "#FFA500",
        Color::Yellow: "#FFFF00",
        Color::Green: "#008000",
        Color::Blue: "#0000FF",
        Color::Indigo: "#4B0082",
        Color::Violet: "#EE82EE",
    });

    println!("Red hex: {}", color_hex.get(&Color::Red).unwrap());
    println!("Blue hex: {}", color_hex.get(&Color::Blue).unwrap());

    // Enum set: check membership
    let warm_colors = fz_scalar_set!({Color::Red, Color::Orange, Color::Yellow});

    println!("\nIs Red warm? {}", warm_colors.contains(&Color::Red));
    println!("Is Blue warm? {}", warm_colors.contains(&Color::Blue));

    // Discriminants don't have to be contiguous.
    let messages = fz_scalar_map!({
        Status::Ok: "All good",
        Status::NotFound: "Nothing here",
        Status::InternalError: "Our fault",
    });

    println!("\nNot found: {}", messages.get(&Status::NotFound).unwrap());

    // Structs work the same way as the scalar they wrap, here with data that's only known at run time.
    let users = FzScalarMap::from([(UserId(17), "Alice"), (UserId(42), "Bob")]);

    println!("\nUser 42: {}", users.get(&UserId(42)).unwrap());

    // Use with generics via the Map trait
    let opposites = fz_scalar_map!({
        Direction::North: Direction::South,
        Direction::South: Direction::North,
        Direction::East: Direction::West,
        Direction::West: Direction::East,
    });

    print_opposites(opposites);
}

fn print_opposites<M>(map: M)
where
    M: Map<Direction, Direction>,
{
    println!("\nDirection opposites:");
    for (dir, opp) in map.iter() {
        println!("  {dir:?} -> {opp:?}");
    }
}
