//! `tr build --help`.

pub(crate) fn print_help() {
    println!("tr build — AOT via codegen + obj + link");
    println!();
    println!(
        "USAGE: tr build <input.ts> -o <output> [--no-strip] [--target <triple>] \
         [--target-cpu <name>] [--conditions <name>]... [--production] [--deny-net]"
    );
    println!();
    println!("  --target     the triple to link for (default: the host's; supported:");
    println!("               {})", torajs_target::Implemented);
    println!("  --target-cpu the arm64 core to generate code for (default: any Apple");
    println!("               core on Darwin, the Armv8.0 baseline on Linux; supported:");
    println!("               {})", crate::target_cpu::names());
    println!("  --no-strip   keep the runtime's symbols in the artifact's symbol table");
    println!("               (default strips them; user functions always stay)");
    println!("  --conditions a package exports / imports condition to match besides");
    println!(
        "               the target profile's defaults (native: {});",
        torajs_target::Profile::Native.conditions().join(", ")
    );
    println!("               repeat for more, also as --conditions=<name>");
    println!("  --production lower JSX to the automatic runtime's production form");
    println!("               (`NODE_ENV`, when production or development, decides instead)");
    println!("  --deny-net   build without network access: fetch rejects with NotCapable");
}
