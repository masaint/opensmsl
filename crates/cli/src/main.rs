fn main()->anyhow::Result<()>{
 let eps=transport::list()?.into_iter().filter(|e|e.supported()).collect::<Vec<_>>();
 anyhow::ensure!(eps.len()==1,"Expected a single SU-1 DSP");
 let mut dev=device::physical(&eps[0].path)?;
 let bank=dev.read()?;
 println!("{}",serde_json::to_string_pretty(&bank)?);Ok(())
}
