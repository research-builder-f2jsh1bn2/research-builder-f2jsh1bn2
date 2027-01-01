/* Copyright (c) 2026 Kuan Wei (Greg) Soh. All rights reserved. */

/*
Question 1
What is Cargo?
Cargo is the official build system and package manager of Rust. It is included automatically when users install via rustup. Some of the key features include version control, dependency management, building & compiling, tasks & scripts, and project generation tool.
*/

/*
Question 2
What are the components of a Rust program?

Basic structure:
Common files: main.rs (for executables) or lib.rs (for libraries)
Cargo.toml: Configuration file for managing dependencies and project settings.

Key Definitions:
Main Function: Entry point where the program execution begins.
Extern Function: Declares functions from external libraries.

Language Syntax:
Uses the standard naming convention.
Utilizes camelCase as the preferred style.
*/

/* 
Question 3
What is shadowing in Rust and give an example of how it's used?
Shadowing is unique to Rust and allows users to redefine variables. This can be useful to update mutability characteristics and change the variable's type.
*/

/* Question 4
What are the commands for Rust?
cargo build: compiles your project in debug mode
cargo run: compiles and immediately executes your program
cargo run --release: for the final or production run
cargo test: runs all unit and integration tests
cargo fmt: format the entire project
*/