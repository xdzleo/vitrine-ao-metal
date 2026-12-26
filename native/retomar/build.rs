//! O MinHook (C, o mesmo das outras peças do Matrix) vai dentro da DLL.
fn main() {
    let hook = std::path::Path::new("../../vendor/minhook/src");
    println!("cargo:rerun-if-changed=../../vendor/minhook");
    let mut b = cc::Build::new();
    b.include("../../vendor/minhook/include").opt_level(2);
    for f in ["buffer.c", "hook.c", "trampoline.c", "hde/hde64.c"] { b.file(hook.join(f)); }
    b.compile("minhook");
}
