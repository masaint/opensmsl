use transport::Link;
fn main()->anyhow::Result<()>{
 let eps=transport::list()?;for ep in &eps{println!("{:?}",ep)}
 if std::env::args().nth(1).as_deref()!=Some("info"){return Ok(())}
 let mut dev=device::open(&eps.iter().find(|e|e.supported()).expect("device").path)?;
 println!("Verified");
 for (cmd,args) in [(0x8f,vec![]),(0xf1,vec![]),(0x91,vec![]),(0xb4,vec![]),(0x9e,vec![]),(0x8b,vec![255]),(0x8e,vec![7,0]),(0x8e,vec![7,1]),(0x8e,vec![7,31]),(0x8e,vec![0,0]),(0x8e,vec![0,10]),(0x8b,vec![8]),(0x8e,vec![8,1])]{
 let r=dev.exchange(protocol::frame(cmd,&args))?;
 println!("{:02x?}",&r[..if cmd==0x8f{39}else{24}])
 }
 Ok(())
}
