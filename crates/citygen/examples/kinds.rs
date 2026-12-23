use std::collections::BTreeMap;
fn main(){let mut m:BTreeMap<String,(Vec<u32>,usize)>=BTreeMap::new();for s in 1..=8u64{let c=citygen::City::new(s);for p in &c.places{let k=format!("{:?} / {}",p.kind,p.name.split(',').next().unwrap());let e=m.entry(k).or_insert((vec![0;8],0));e.0[s as usize-1]+=1;}}
for (k,v) in m{println!("{k}: {:?}",v.0);}}
