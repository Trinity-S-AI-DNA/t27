//! The object file `t27b build` writes: a Mach-O MH_OBJECT for arm64 (specs/tri/t27b/macho.t27) or an
//! ELF64 ET_REL for aarch64 Linux (specs/tri/t27b/elf.t27, #8947). Each plan decides the layout, the
//! symbols, the string table, the relocations and every byte; this file flattens a linked image into
//! the tables they read ("the image both object writers read" in macho.t27) and sizes the buffer.

use crate::codegen::{data_layout, Linked};

#[path = "../../../gen/rust/tri/t27b/macho.rs"]
#[allow(dead_code, unused_parens, unused_mut, unused_assignments, unused_variables, non_snake_case, non_upper_case_globals, clippy::all)]
mod spec; // t27c gen-rust of specs/tri/t27b/macho.t27

#[path = "../../../gen/rust/tri/t27b/elf.rs"]
#[allow(dead_code, unused_parens, unused_mut, unused_assignments, unused_variables, non_snake_case, non_upper_case_globals, clippy::all)]
mod elf; // t27c gen-rust of specs/tri/t27b/elf.t27

/// Each function's symbol ("" for none), and a note for each one refused: elf.t27's `export_kind` (#8948).
pub fn symbols(prog: &crate::ir::Program) -> (Vec<String>, Vec<String>) {
    let k = |i: usize| elf::export_kind(prog.funcs[i].name.as_bytes(), prog.internal_abi.contains(&(i as u32)));
    let notes = (0..prog.funcs.len()).filter(|&i| k(i) == elf::REFUSED).map(|i| format!("`{}` {}", prog.funcs[i].name, elf::REFUSED_NOTE)).collect();
    ((0..prog.funcs.len()).map(|i| if k(i) == elf::EXPORT { prog.funcs[i].name.clone() } else { String::new() }).collect(), notes)
}

/// Serialise a linked image (no prefix) with one global symbol per function.
/// `names[i]` is the t27 name of function i; the symbol is `_` + name. An
/// empty name exports nothing (a function only other functions call).
/// `data` is `Program::data`, referenced by `linked.data_refs`.
pub fn object(linked: &Linked, names: &[String], data: &[Vec<u8>]) -> Vec<u8> {
    write(linked, names, data, &[], false)
}

/// The Mach-O object with the __DATA zerofill group carrying `Program::globals`: vm size = their
/// layout bytes, no file bytes (specs/tri/t27b/macho.t27 write_object_g).
pub fn object_g(linked: &Linked, names: &[String], data: &[Vec<u8>], globals: &[Vec<u8>]) -> Vec<u8> {
    eprintln!("DBG object_g: globals={} entries, total={} bytes, data={} blobs", globals.len(), globals.iter().map(|b| b.len()).sum::<usize>(), data.len());
    // the zerofill blob needs its vm size in lens even though its bytes are not in the file:
    // data_layout gives the layout (per-var offsets + the total)
    let (_, g_len) = data_layout(globals);
    let mut lens: Vec<u8> = data.iter().flat_map(|b| (b.len() as u64).to_le_bytes()).collect();
    lens.extend((g_len as u64).to_le_bytes());
    let blobs: Vec<u8> = data.iter().flatten().copied().collect();
    // ONE zerofill blob carries all the globals: nglob=1, zf_from=ndata
    // the spec reads the addends with its 16-byte ROW stride (get_u64(addends, ROW * i))
    // the spec reads addends with a 16-byte ROW stride (get_u64(addends, ROW * i)): addend u64
    // + reserved u64 per row
    let mut ads: Vec<u8> = Vec::new();
    for a in &linked.data_addends {
        ads.extend((*a as u64).to_le_bytes());
        ads.extend(0u64.to_le_bytes());
    }
    write_g(linked, names, &blobs, &ads, &lens, data.len(), 1, data.len())
}

/// write() against the new spec entry points (object_len_g / write_object_g, __DATA zerofill).
pub fn write_g(linked: &Linked, names: &[String], blobs: &[u8], addends: &[u8], lens: &[u8], ndata: usize, nglob: usize, zf_from: usize) -> Vec<u8> {
    let text: Vec<u8> = linked.code.iter().flat_map(|w| w.to_le_bytes()).collect();
    let nm: Vec<u8> = names.iter().flat_map(|n| n.bytes().chain([0])).collect();
    let fns: Vec<u8> = linked.offsets.iter().zip(&linked.sizes).flat_map(|(o, &s)| [o.map_or(0, |o| o as u64 + 1), s as u64]).flat_map(|x| x.to_le_bytes()).collect();
    let refs: Vec<u8> = linked.data_refs.iter().flat_map(|&(p, k)| [p as u64, k as u64]).flat_map(|x| x.to_le_bytes()).collect();
    eprintln!("DBG write_g->write_object_g ndata={} nglob={} zf={}", ndata, nglob, zf_from);
    let mut w = vec![0u8; spec::object_len_g(&nm, &fns, &refs, lens, text.len(), ndata, nglob)];
    spec::write_object_g(&mut w, &text, &nm, &fns, &refs, blobs, lens, ndata, nglob);
    w
}

/// The same image as an ELF object: the symbol is the bare name, and `globals` (`Program::globals`) are in .data.
pub fn elf_object(linked: &Linked, names: &[String], data: &[Vec<u8>], globals: &[Vec<u8>]) -> Vec<u8> {
    write(linked, names, data, globals, true)
}

fn write(linked: &Linked, names: &[String], data: &[Vec<u8>], globals: &[Vec<u8>], as_elf: bool) -> Vec<u8> {
    let le = |v: Vec<u64>| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
    let text: Vec<u8> = linked.code.iter().flat_map(|w| w.to_le_bytes()).collect();
    let nm: Vec<u8> = names.iter().flat_map(|n| n.bytes().chain([0])).collect();
    let fns = le(linked.offsets.iter().zip(&linked.sizes).flat_map(|(o, &s)| [o.map_or(0, |o| o as u64 + 1), s as u64]).collect());
    let refs = le(linked.data_refs.iter().flat_map(|&(p, k)| [p as u64, k as u64]).collect());
    let lens = le(data.iter().chain(globals).map(|b| b.len() as u64).collect());
    let blobs: Vec<u8> = data.iter().chain(globals).flatten().copied().collect();
    let n = data.len();
    if as_elf {
        let mut w = vec![0u8; elf::elf_size(&nm, &fns, &refs, &lens, text.len(), n)];
        elf::write_elf(&mut w, &text, &nm, &fns, &refs, &blobs, &lens, n);
        return w;
    }
    let mut w = vec![0u8; spec::object_len(&nm, &fns, &refs, &lens, text.len(), n)];
    spec::write_object(&mut w, &text, &nm, &fns, &refs, &blobs, &lens, n);
    w
}
