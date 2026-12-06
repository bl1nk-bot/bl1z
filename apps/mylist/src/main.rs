#[allow(dead_code)]
mod icons;
#[allow(dead_code)]
mod theme;

fn main() {
    // Renderer and desktop lifecycle (GPUI bootstrap, theme::apply, A2UI as a
    // supplementary surface) are wired in the app-renderer phase.
    println!("{}", mylist_core::PACKAGE_NAME);
}
