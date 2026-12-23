fn main(){
 let p="../../src/textures.rs"; println!("cargo:rerun-if-changed={p}");
 let s=std::fs::read_to_string(p).unwrap().replace("\r\n","\n");
 let a=s.find("use bevy::{").unwrap(); let b=s[a..].find("};\n").unwrap()+a+3;
 let c=s.find("fn image(side").unwrap();
 let t=format!("{}{}\npub fn all(side:usize)->Vec<Vec<u8>>{{ALL.iter().map(|l|layer(*l,side).0).collect()}}\n",&s[..a],&s[b..c]);
 let t=t.lines().filter(|l|!l.starts_with("//!")).collect::<Vec<_>>().join("\n");
 std::fs::write(format!("{}/tex.rs",std::env::var("OUT_DIR").unwrap()),t).unwrap();
}
