use anyhow::{ensure, Result};
pub type Frame=[u8;64];
pub fn frame(cmd:u8,args:&[u8])->Frame{
 let mut r=[0;64];r[..3].copy_from_slice(&[1,0x77,cmd]);r[3..3+args.len()].copy_from_slice(args);r
}
pub fn parse(b:&[u8])->Result<Frame>{
 ensure!(b.len()==64 && b[..2]==[1,0x77],"Invalid HID report");
 Ok(b.try_into().unwrap())
}
pub fn text(bytes:&[u8])->Result<String>{ Ok(std::str::from_utf8(bytes.split(|b|*b==0).next().unwrap())?.to_owned()) }


use serde::{Serialize,Deserialize};
#[derive(Debug,Clone,Copy,Serialize,Deserialize,PartialEq,Eq)]
pub enum Kind{PK,LS,HS,LP,HP,BP,AP}
impl Kind{
 pub const ALL:[Kind;7]=[Self::PK,Self::LS,Self::HS,Self::LP,Self::HP,Self::BP,Self::AP];
 pub fn code(self)->u8{match self{Self::PK=>2,Self::LS=>9,Self::HS=>10,Self::LP=>3,Self::HP=>4,Self::BP=>5,Self::AP=>1}}
 pub fn name(self)->&'static str{match self{Self::PK=>"Bell",Self::LS=>"Low shelf",Self::HS=>"High shelf",Self::LP=>"Low pass",Self::HP=>"High pass",Self::BP=>"Band pass",Self::AP=>"All pass"}}
 pub fn gain(self)->bool{matches!(self,Self::PK|Self::LS|Self::HS)}
}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq)]
pub struct Band{
 #[serde(rename="type")]pub kind:Kind,
 #[serde(rename="f0",alias="freq")]pub hz:f32,
 #[serde(rename="Q",alias="q")]pub q:f32,pub gain:f32,pub enabled:bool,
 #[serde(default,skip_serializing_if="Option::is_none")]pub bw:Option<f32>
}
impl Band{
 pub fn flat(hz:f32)->Self{Self{kind:Kind::PK,hz,q:1.4,gain:0.,enabled:false,bw:None}}
 pub fn validate(&self)->Result<()>{
 ensure!((20.0..=20000.0).contains(&self.hz),"Frequency outside 20–20000 Hz");
 ensure!((0.1..=12.).contains(&self.q),"Q outside 0.1–12");
 ensure!((-24.0..=12.).contains(&self.gain),"Gain outside -24…+12 dB");
 if let Some(b)=self.bw {ensure!(b.is_finite() && (0.0..=200000.0).contains(&b),"Invalid bandwidth")}
 Ok(())
 }
 pub fn width(&self)->f32{self.bw.unwrap_or(self.hz/self.q)}
 pub fn decode(r:&Frame,m:u8,i:u8)->Result<Self>{
 ensure!(r[..5]==[1,119,142,m,i],"Wrong band reply {m}/{i}: {:02x?}",&r[..6]);
 let num=|k:usize| f32::from_le_bytes(r[k..k+4].try_into().unwrap());
 let kind=if r[5]==0{Kind::PK}else{Kind::ALL.into_iter().find(|a|a.code()==r[5]).ok_or_else(||anyhow::anyhow!("Unsupported type {}",r[5]))?};
 let b=Self{kind,hz:num(6),q:num(10),bw:Some(num(14)),gain:num(18),enabled:r[5]!=0};
 b.validate()?; Ok(b)
 }
 pub fn equivalent(&self,b:&Band)->bool{
 self.enabled==b.enabled && (!self.enabled || self.kind==b.kind) && (self.hz-b.hz).abs()<0.01 && (self.gain-b.gain).abs()<0.001 && (self.q-b.q).abs()<0.0001 && (self.width()-b.width()).abs()<0.05
 }
}
#[derive(Debug,Clone,Serialize,Deserialize,PartialEq)]
pub struct Profile{
 pub version:u32,pub name:String,
 #[serde(rename="postGain")]pub post:i32,pub bands:Vec<Band>
}
impl Profile{
 pub fn validate(&self)->Result<()>{
 ensure!(self.version==1,"Unsupported preset version");
 ensure!((1..=32).contains(&self.bands.len()),"Expected 1–32 bands");
 ensure!((-50..=0).contains(&self.post),"Post gain outside -50…0 dB");
 ensure!(!self.name.trim().is_empty()&&!self.name.chars().any(char::is_control),"Invalid profile name");
 for (n,b) in self.bands.iter().enumerate(){b.validate().map_err(|e|anyhow::anyhow!("Band {}: {}",n+1,e))?}Ok(())
 }
 pub fn same(&self,b:&Self)->bool{self.name==b.name&&self.post==b.post&&self.bands.len()==b.bands.len()&&self.bands.iter().zip(&b.bands).all(|(x,y)|x.equivalent(y))}
}
#[derive(Clone,Debug,PartialEq,Serialize,Deserialize)]
pub struct Bank{pub firmware:String,pub active:u8,pub enabled:bool,pub count:u8,pub factory:u8,pub slots:Vec<Profile>}
impl Bank{
 pub fn current(&self)->&Profile{&self.slots[self.active as usize]}
 pub fn validate(&self)->Result<()>{
 ensure!(self.firmware=="hf87611_v8.1.5_b00"&&self.factory==7&&self.slots.len()==10&&self.active<10&&[8,16,24,32].contains(&self.count),"Unexpected device layout");
 for p in &self.slots{p.validate()?;ensure!(p.name.len()<=16&&p.bands.len()==self.count as usize,"Invalid slot dimensions")}
 Ok(())
 }
}

