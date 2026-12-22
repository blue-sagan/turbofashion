use serde::{Deserialize,Serialize};
use sha2::{Digest, Sha256};
use wasm_bindgen::JsValue;
use uuid::Uuid;
use worker::*;
#[derive(Clone,Serialize,Deserialize)] struct User{id:String,email:String,role:String}
#[derive(Deserialize)] struct Movement{variant_id:String,quantity_delta:i64,reason:String}
#[derive(Deserialize)] struct Sale{ idempotency_key:String,payment_method:String,discount_minor:i64,items:Vec<Line> }
#[derive(Deserialize)] struct Line{variant_id:String,quantity:i64}
fn reply<T:Serialize>(v:&T,status:u16)->Result<Response>{Response::from_json(v)?.with_status(status)}
fn error(s:&str,status:u16)->Result<Response>{reply(&serde_json::json!({"error":s}),status)}
fn token_hash(token:&str)->String{hex::encode(Sha256::digest(token.as_bytes()))}
fn jn(value:i64)->JsValue{JsValue::from_f64(value as f64)}
fn cookie(req:&Request)->Option<String>{req.headers().get("Cookie").ok().flatten()?.split(';').map(str::trim).find_map(|p|{let(k,v)=p.split_once('=')?;(k=="tf_session").then(||v.to_string())})}
async fn auth(req:&Request,env:&Env)->Result<Option<User>>{
 let Some(token)=cookie(req) else{return Ok(None)};let hashed=token_hash(&token);
 let db=env.d1("DB")?;
 db.prepare("SELECT u.id,u.email,u.role FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?1 AND s.expires_at>datetime('now') AND u.active=1 AND u.verified_at IS NOT NULL")
 .bind(&[hashed.into()])?.first::<User>(None).await
}
#[event(fetch)]
pub async fn main(mut req:Request,env:Env,_ctx:Context)->Result<Response>{
 let path=req.path();let method=req.method();
 if path=="/api/health"{return reply(&serde_json::json!({"ok":true,"service":"turbo-fashions"}),200)}
 if !path.starts_with("/api/"){return Response::error("Not found",404)}
 let user=match auth(&req,&env).await?{Some(u)=>u,None=>return error("Authentication required",401)};
 let db=env.d1("DB")?;
 if path=="/api/me"{return reply(&serde_json::json!({"user":user}),200)}
 if path=="/api/inventory/movements"&&method==Method::Post{
  if user.role!="admin"{return error("Administrator permission required",403)}
  let m:Movement=req.json().await?;if m.quantity_delta==0||m.reason.trim().is_empty(){return error("A non-zero quantity and reason are required",400)}
  let id=Uuid::new_v4().to_string();
  db.prepare("INSERT INTO inventory_movements(id,variant_id,quantity_delta,reason,actor_id,reference_type) VALUES(?1,?2,?3,?4,?5,'manual')")
   .bind(&[id.clone().into(),m.variant_id.into(),jn(m.quantity_delta),m.reason.into(),user.id.into()])?.run().await?;
  return reply(&serde_json::json!({"ok":true,"movement_id":id}),201)
 }
 if path=="/api/sales"&&method==Method::Post{
  let s:Sale=req.json().await?;
  if s.idempotency_key.trim().is_empty()||s.items.is_empty()||s.items.len()>100||s.discount_minor<0||!["cash","card","mobile_money","other"].contains(&s.payment_method.as_str()){return error("Invalid sale request",400)}
  if let Some(existing)=db.prepare("SELECT id,receipt_number,total_minor FROM sales WHERE idempotency_key=?1").bind(&[s.idempotency_key.clone().into()])?.first::<serde_json::Value>(None).await?{return reply(&existing,200)}
  let mut rows=Vec::new();let mut subtotal=0i64;
  for line in &s.items{
   if line.quantity<=0{return error("Quantity must be positive",400)}
   let Some(v)=db.prepare("SELECT v.id,v.sku,v.size,v.colour,v.price_minor,v.quantity,v.active,p.name FROM product_variants v JOIN products p ON p.id=v.product_id WHERE v.id=?1").bind(&[line.variant_id.clone().into()])?.first::<serde_json::Value>(None).await? else{return error("Variant not found",404)};
   let qty=v["quantity"].as_i64().unwrap_or(0);let price=v["price_minor"].as_i64().unwrap_or(-1);
   if v["active"].as_i64()!=Some(1)||line.quantity>qty{return error("Insufficient stock or inactive variant",409)}
   let Some(amount)=price.checked_mul(line.quantity) else{return error("Sale total overflow",400)};
   let Some(next)=subtotal.checked_add(amount) else{return error("Sale total overflow",400)};subtotal=next;
   rows.push((v,line.quantity,price,amount));
  }
  if s.discount_minor>subtotal{return error("Discount exceeds subtotal",400)}
  let id=Uuid::new_v4().to_string();let receipt=format!("TF-{}",Uuid::new_v4().simple());let total=subtotal-s.discount_minor;
  let mut batch=vec![db.prepare("INSERT INTO sales(id,receipt_number,idempotency_key,staff_id,subtotal_minor,discount_minor,total_minor,payment_method) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)").bind(&[id.clone().into(),receipt.clone().into(),s.idempotency_key.into(),user.id.clone().into(),jn(subtotal),jn(s.discount_minor),jn(total),s.payment_method.into()])?];
  for (v,qty,price,amount) in rows{
   let item=Uuid::new_v4().to_string();
   batch.push(db.prepare("INSERT INTO sale_items(id,sale_id,variant_id,product_name,sku,size,colour,quantity,unit_price_minor,discount_minor,line_total_minor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,0,?10)")
   .bind(&[item.into(),id.clone().into(),v["id"].as_str().unwrap_or("").to_string().into(),v["name"].as_str().unwrap_or("").to_string().into(),v["sku"].as_str().unwrap_or("").to_string().into(),v["size"].as_str().unwrap_or("").to_string().into(),v["colour"].as_str().unwrap_or("").to_string().into(),qty.into(),jn(price),jn(amount)])?);
  }
  // D1 batch is atomic. Trigger-generated inventory movements roll back with the sale on any failure.
  db.batch(batch).await?;
  return reply(&serde_json::json!({"id":id,"receipt_number":receipt,"total_minor":total}),201)
 }
 if path=="/api/products"&&method==Method::Get{
  let r=db.prepare("SELECT p.id product_id,p.name,v.id variant_id,v.sku,v.size,v.colour,v.price_minor,v.quantity,v.low_stock_threshold,v.active,p.image_key FROM products p JOIN product_variants v ON v.product_id=p.id WHERE p.active=1 AND v.active=1 ORDER BY p.name").all().await?;
  return reply(&serde_json::json!({"products":r.results}),200)
 }
 if path=="/api/sales"&&method==Method::Get{
  let r=db.prepare("SELECT s.id,s.receipt_number,s.total_minor,s.payment_method,s.created_at,u.email staff_email FROM sales s JOIN users u ON u.id=s.staff_id ORDER BY s.created_at DESC LIMIT 100").all().await?;
  return reply(&serde_json::json!({"sales":r.results}),200)
 }
 if path=="/api/auth/logout"&&method==Method::Post{
  if let Some(t)=cookie(&req){let hashed=token_hash(&t);db.prepare("DELETE FROM sessions WHERE token_hash=?1").bind(&[hashed.into()])?.run().await?}
  let mut r=Response::empty()?;r.headers_mut().set("Set-Cookie","tf_session=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0")?;return Ok(r)
 }
 error("Endpoint not implemented",404)
}