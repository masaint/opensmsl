use anyhow::{Result,ensure,Context};
use protocol::*;
use transport::{Link,Usb};
use ed25519_dalek::{Signature,VerifyingKey};
fn authenticate(link:&mut dyn Link)->Result<()>{
 let mut challenge=[0u8;34];challenge[1]=1;
 getrandom::fill(&mut challenge[2..]).map_err(|_|anyhow::anyhow!("Windows random source unavailable"))?;
 let a=link.exchange(frame(0xc0,&challenge))?;
 ensure!(a[3..6]==[0,0,1],"Device did not accept authentication v1");
 let mut sig=[0;64];
 for (idx,dst) in sig.chunks_mut(57).enumerate(){
 let f=link.exchange(frame(0xc0,&[1,idx as u8]))?;
 ensure!(f[3..7]==[1,0,idx as u8,dst.len() as u8],"Unexpected signature fragment");
 dst.copy_from_slice(&f[7..7+dst.len()]);
 }
 let key=VerifyingKey::from_bytes(&[0x55,0x20,0xa1,0x1b,0xbd,0x7e,0x7f,0xe9,0x85,0xf3,0x58,0x84,0x5f,0xd3,0x8c,0x45,0xa1,0x83,0x86,0x64,0xcf,0x59,0x31,0xc5,0x90,0xbf,0xd8,0x39,0xc8,0x43,0x63,0xe3])?;
 key.verify_strict(&[b"XMOS-A316-AUTH-V1".as_slice(),&challenge[2..]].concat(),&Signature::from_bytes(&sig)).context("Device signature rejected")?;
 Ok(())
}
pub struct Controller<L:Link>{link:L,pub firmware:String}
impl<L:Link> Controller<L>{
 pub fn connect(mut link:L)->Result<Self>{
 authenticate(&mut link)?;
 let id=link.exchange(frame(0x8f,&[]))?;
 ensure!(id[3..7]==[0xdd,0x85,0x2a,0x15]&&text(&id[7..23])?=="SMSL SU-1 DSP"&&text(&id[23..39])?=="SMSL","Unexpected device");
 let fw=link.exchange(frame(0xf1,&[]))?;
 ensure!(fw[3]<=60,"Version length");
 let firmware=text(&fw[4..4+fw[3] as usize])?;
 ensure!(firmware=="hf87611_v8.1.5_b00","Unsupported firmware {firmware}");
 let counts=link.exchange(frame(0x91,&[]))?;
 ensure!(counts[3..5]==[10,7],"Unexpected slot counts");
 Ok(Self{link,firmware})
 }
 fn ask(&mut self,code:u8,args:&[u8])->Result<Frame>{self.link.exchange(frame(code,args)).with_context(||format!("Query {code:02X} {args:?}"))}
 pub fn count(&mut self)->Result<u8>{let n=self.ask(0xb4,&[])?[3];ensure!([8,16,24,32].contains(&n),"Unsupported band count {n}");Ok(n)}
 pub fn enabled(&mut self)->Result<bool>{let n=self.ask(0x9e,&[])?[3];ensure!(n<=1,"Invalid EQ state");Ok(n!=0)}
 pub fn meta(&mut self,m:u8)->Result<(u8,i32,String)>{
 ensure!(m==255||m<10,"Slot out of range");
 let r=self.ask(139,&[m])?;ensure!(r[3]<10&&(m==255||r[3]==m),"Mode mismatch");
 Ok((r[3],i32::from_le_bytes(r[4..8].try_into()?),text(&r[8..24])?))
 }
 pub fn band(&mut self,m:u8,i:u8)->Result<Band>{
 ensure!(m<10&&i<32,"Band address");
 let r=self.ask(142,&[m,i])?;
 Band::decode(&r,m,i).with_context(||format!("Reading {m}/{i}: {:02x?}",&r[..22]))
 }
 pub fn read_profile(&mut self,m:u8,n:u8)->Result<Profile>{
 let (_,post,name)=self.meta(m)?;
 let bands=(0..n).map(|i|self.band(m,i)).collect::<Result<Vec<_>>>()?;
 Ok(Profile{version:1,name,post,bands})
 }
 pub fn read(&mut self)->Result<Bank>{
 let count=self.count()?;let enabled=self.enabled()?;let active=self.meta(255)?.0;
 let slots=(0..10).map(|m|self.read_profile(m,count)).collect::<Result<_>>()?;
 ensure!(self.meta(255)?.0==active&&self.count()?==count&&self.enabled()?==enabled,"Device changed during read");
 let bank=Bank{firmware:self.firmware.clone(),active,count,enabled,factory:7,slots};bank.validate()?;Ok(bank)
 }
}
pub fn physical(path:&str)->Result<Controller<Usb>>{Controller::connect(Usb::open(path)?)}


impl<L:Link> Controller<L>{
 pub fn set_band(&mut self,m:u8,i:u8,b:&Band,n:u8)->Result<()>{
 ensure!(i<n,"Invalid index");
 self.link.send(encode_band(m,i,b)?)?;
 let actual=self.band(m,i)?;
 ensure!(b.equivalent(&actual),"Readback differs at slot {m}, band {}: {actual:?}",i+1);Ok(())
 }
 pub fn set_meta(&mut self,m:u8,post:i32,name:&str)->Result<()>{
 self.link.send(encode_meta(m,post,name)?)?;
 ensure!(self.meta(m)?==(m,post,name.into()),"Name or post gain rejected");Ok(())
 }
 pub fn select(&mut self,m:u8)->Result<()>{
 ensure!(m<10,"Slot out of range");
 self.link.send(frame(138,&[m]))?;
 ensure!(self.meta(255)?.0==m,"Slot selection rejected");Ok(())
 }
 pub fn enable(&mut self,on:bool)->Result<()>{
 let _ack=self.ask(157,&[on as u8])?;
 ensure!(self.enabled()?==on,"Enable state rejected");Ok(())
 }
 pub fn persist(&mut self,m:u8)->Result<()>{
 ensure!((7..10).contains(&m),"Select a user slot before saving");
 let a=self.ask(146,&[m])?;
 ensure!(a[3]==0,"Save rejected ({})",a[3]);
 ensure!(self.meta(255)?.0==m,"Save did not activate selected slot");Ok(())
 }
 pub fn resize(&mut self,n:u8)->Result<()>{
 ensure!([8,16,24,32].contains(&n),"Invalid band count");
 let a=self.ask(179,&[n])?;ensure!(a[3..5]==[0,n]&&self.count()?==n,"Band count rejected");Ok(())
 }
}

