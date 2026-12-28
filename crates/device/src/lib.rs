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
pub fn open(path:&str)->Result<Usb>{let mut l=Usb::open(path)?;authenticate(&mut l)?;Ok(l)}

