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

