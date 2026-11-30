fn main() {
    // Claude Code runs this exe for every hook event. By default Rust links the
    // Visual C++ runtime (VCRUNTIME140.dll) dynamically, and a clean Windows PC
    // without the VC++ Redistributable doesn't have it: the bridge then fails
    // to start, and nothing reaches the island. Link that part statically, as
    // tauri-build already does for the app (the Universal CRT stays dynamic; it
    // is part of Windows 10 and 11).
    static_vcruntime::metabuild();
}
