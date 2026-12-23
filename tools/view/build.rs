fn main(){
 // Картинки кладут рядом с игрой: путь к ним от сгенерированного файла другой.
 let assets=std::fs::canonicalize("../../assets").unwrap(); println!("cargo:rerun-if-changed={}",assets.display());
 let p="../../src/textures.rs"; println!("cargo:rerun-if-changed={p}");
 let s=std::fs::read_to_string(p).unwrap().replace("\r\n","\n");
 let a=s.find("use bevy::{").unwrap(); let b=s[a..].find("};\n").unwrap()+a+3;
 let c=s.find("fn image(side").unwrap();
 let t=format!("{}use crate::picture::*;\n{}\npub fn all(side:usize)->Vec<Vec<u8>>{{ALL.iter().map(|l|layer(*l,side).0).collect()}}\n",&s[..a],&s[b..c]);
 let t=t.replace("\"../assets/",&format!("\"{}/",assets.display().to_string().replace('\\',"/")));
 let t=t.lines().filter(|l|!l.starts_with("//!")).collect::<Vec<_>>().join("\n");
 std::fs::write(format!("{}/tex.rs",std::env::var("OUT_DIR").unwrap()),t).unwrap();
 // Детали техники из `fittings.rs`: только сборка форм, без спрайтов и материалов Bevy.
 let p="../../src/fittings.rs"; println!("cargo:rerun-if-changed={p}");
 let s=std::fs::read_to_string(p).unwrap().replace("\r\n","\n");
 let a=s.find("#[derive(Clone, Copy)]\nenum Ink").unwrap(); let b=s[a..].find("}\n").unwrap()+a+2;
 let c=s.find("type Kit = ").unwrap(); let d=s.find("pub fn plugin(").unwrap();
 // Вывески новых зданий собраны из картинки: их здесь нет.
 let e=s.find("/// Лист вывесок").or_else(||s.find("fn boards(")).unwrap(); let f=s.find("/// Колесо сбоку").unwrap();
 let t=format!("use crate::forms::*;\nuse std::f32::consts::{{FRAC_PI_2, PI}};\nconst SIZE: Vec2 = Vec2::new(4.6, 1.15);\n{}\n{}",s[a..b].replace("enum Ink","pub enum Ink"),[&s[c..e],&s[f..d]].concat().replace("\nfn ","\npub fn "));
 std::fs::write(format!("{}/fit.rs",std::env::var("OUT_DIR").unwrap()),t).unwrap();
}
